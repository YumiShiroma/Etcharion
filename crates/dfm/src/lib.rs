//! Design-for-manufacturing checks.
//!
//! A profile is data: a named set of fabrication limits. The engine applies it
//! to the canonical board and returns immutable findings with the measured
//! value, the limit and the position, sorted so two runs on the same board
//! produce the same report.
//!
//! Connectivity is passed in as a net map, not computed here: the DFM crate
//! does not know the netlist crate, and a caller that has connectivity can make
//! clearance net-aware without adding an edge to the graph.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::collections::{BTreeMap, BTreeSet};

use etcharion_model::{Board, LayerKind, LayerSide, Nm, ObjectKind, Point};
use serde::{Deserialize, Serialize};
use thiserror::Error;

mod profile;
mod rules;

pub use profile::Profile;
use rules::*;

/// How bad a finding is.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Worth knowing, not a fabrication problem.
    Info,
    /// Out of the preferred range but buildable.
    Warning,
    /// Outside the profile's capability.
    Error,
}

/// One rule violation.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Finding {
    /// Rule identifier, dotted.
    pub rule: String,
    /// Severity.
    pub severity: Severity,
    /// Layer the finding belongs to, empty for board-level rules.
    pub layer: String,
    /// How many violations this finding stands for.
    ///
    /// A clearance rule reports one finding per layer with the worst gap and a
    /// count, because a board with four hundred near-miss pads has one problem,
    /// not four hundred rows. Rules that point at one object each keep a count
    /// of one.
    #[serde(default = "one")]
    pub count: usize,
    /// Measured value in nanometres.
    pub measured_nm: i64,
    /// Limit it broke, in nanometres.
    pub limit_nm: i64,
    /// Position, in nanometres.
    pub position_nm: [i64; 2],
    /// Short explanation.
    pub message: String,
}

/// A reviewed finding that is accepted without changing its measurement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waiver {
    /// Rule identifier.
    pub rule: String,
    /// Layer, when the waiver is layer-specific.
    #[serde(default)]
    pub layer: Option<String>,
    /// Position in millimetres, when the waiver is position-specific.
    #[serde(default)]
    pub position_mm: Option<[f64; 2]>,
    /// Why it is accepted.
    #[serde(default)]
    pub reason: Option<String>,
}

/// A finding that matched a waiver.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WaivedFinding {
    /// Index in the report's findings.
    pub index: usize,
    /// Rule identifier.
    pub rule: String,
    /// Layer.
    pub layer: String,
    /// Position in nanometres.
    pub position_nm: [i64; 2],
    /// Why it was accepted.
    pub reason: Option<String>,
}

/// A finished report.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Report {
    /// Profile that produced it.
    pub profile: String,
    /// Findings, sorted by rule, layer and position.
    pub findings: Vec<Finding>,
    /// Findings accepted by a waiver.
    #[serde(default)]
    pub waived: Vec<WaivedFinding>,
}

impl Report {
    /// Counts active findings of one severity.
    #[must_use]
    pub fn count(&self, severity: Severity) -> usize {
        self.findings
            .iter()
            .enumerate()
            .filter(|(index, finding)| finding.severity == severity && !self.is_waived(*index))
            .count()
    }

    /// Number of waived findings.
    #[must_use]
    pub fn waived_count(&self) -> usize {
        self.waived.len()
    }

    /// Whether a finding index was accepted by a waiver.
    #[must_use]
    pub fn is_waived(&self, index: usize) -> bool {
        self.waived.iter().any(|waived| waived.index == index)
    }

    /// Applies waivers to the report. Measurements are not changed.
    pub fn apply_waivers(&mut self, waivers: &[Waiver]) {
        for waiver in waivers {
            for (index, finding) in self.findings.iter().enumerate() {
                if finding.rule != waiver.rule {
                    continue;
                }
                if let Some(layer) = &waiver.layer
                    && layer != &finding.layer
                {
                    continue;
                }
                if let Some([x, y]) = waiver.position_mm {
                    let dx = (finding.position_nm[0] as f64 / 1e6 - x).abs();
                    let dy = (finding.position_nm[1] as f64 / 1e6 - y).abs();
                    if dx > 0.01 || dy > 0.01 {
                        continue;
                    }
                }
                if self.is_waived(index) {
                    continue;
                }
                self.waived.push(WaivedFinding {
                    index,
                    rule: finding.rule.clone(),
                    layer: finding.layer.clone(),
                    position_nm: finding.position_nm,
                    reason: waiver.reason.clone(),
                });
            }
        }
    }

    /// Renders the report as JSON.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::Profile`] if serialisation fails, which it cannot in
    /// practice.
    pub fn to_json(&self) -> Result<String, DfmError> {
        serde_json::to_string_pretty(self).map_err(|error| DfmError::Profile(error.to_string()))
    }

    /// Renders the report as Markdown.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        let mut text = format!(
            "# DFM report\n\nProfile: **{}**\n\n| Severity | Count |\n|---|---:|\n| error | {} |\n| warning | {} |\n| info | {} |\n",
            self.profile,
            self.count(Severity::Error),
            self.count(Severity::Warning),
            self.count(Severity::Info)
        );
        if self.waived_count() > 0 {
            text.push_str(&format!("\n{} finding(s) waived.\n", self.waived_count()));
        }
        if self.findings.is_empty() {
            text.push_str("\nNo findings.\n");
            return text;
        }
        text.push_str("\n| Rule | Severity | Layer | Count | Measured | Limit | Position |\n|---|---|---|---:|---:|---:|---|\n");
        for finding in &self.findings {
            text.push_str(&format!(
                "| {} | {:?} | {} | {} | {} mm | {} mm | {:.3}, {:.3} |\n",
                finding.rule,
                finding.severity,
                finding.layer,
                finding.count,
                mm(finding.measured_nm),
                mm(finding.limit_nm),
                finding.position_nm[0] as f64 / 1e6,
                finding.position_nm[1] as f64 / 1e6
            ));
        }
        text
    }
}

/// A DFM failure.
#[derive(Debug, Error)]
pub enum DfmError {
    /// No such built-in profile.
    #[error("unknown profile `{0}`; available: jlcpcb, rezonit")]
    UnknownProfile(String),
    /// The profile could not be parsed.
    #[error("cannot read the profile: {0}")]
    Profile(String),
}

/// Object to net id, keyed by layer and object index.
pub type NetMap = BTreeMap<(usize, usize), u32>;

/// Runs every implemented rule without connectivity.
#[must_use]
pub fn run(board: &Board, profile: &Profile) -> Report {
    run_with_nets(board, profile, None)
}

/// Runs every implemented rule, optionally skipping same-net clearance pairs.
#[must_use]
pub fn run_with_nets(board: &Board, profile: &Profile, nets: Option<&NetMap>) -> Report {
    let profile = &profile.resolve(board);
    let mut findings = Vec::new();
    check_board_size(board, profile, &mut findings);
    check_outline(board, &mut findings);
    check_trace_width(board, profile, &mut findings);
    check_drills(board, profile, &mut findings);
    check_aspect(board, profile, &mut findings);
    check_annular(board, profile, &mut findings);
    check_mask_expansion(board, profile, &mut findings);
    check_silkscreen_width(board, profile, &mut findings);
    check_silkscreen_over_pad(board, profile, &mut findings);
    check_mask_web(board, profile, &mut findings);
    check_mask_trace_clearance(board, profile, &mut findings);
    check_paste_wall(board, profile, &mut findings);
    check_hole_spacing(board, profile, &mut findings);
    check_assembly(board, &mut findings);
    check_copper_to_edge(board, profile, &mut findings);
    check_spacing(board, profile, nets, &mut findings);
    check_region_spacing(board, profile, nets, &mut findings);

    let mut findings = aggregate(findings);

    findings.sort_by(|left, right| {
        (
            &left.rule,
            &left.layer,
            left.position_nm[1],
            left.position_nm[0],
        )
            .cmp(&(
                &right.rule,
                &right.layer,
                right.position_nm[1],
                right.position_nm[0],
            ))
    });

    Report {
        profile: profile.id.clone(),
        findings,
        waived: Vec::new(),
    }
}

/// Rules that report once per layer with a count of the violations.
///
/// These are the clearance rules: their findings point at a pair or an object,
/// but the answer a shop needs is "how many, and how bad is the worst".
const AGGREGATED_RULES: [&str; 7] = [
    "copper.spacing",
    "drill.hole_to_hole",
    "mask.bridging",
    "silkscreen.min_width",
    "silkscreen.pad_clearance",
    "mask.trace_clearance",
    "paste.stencil_wall",
];

/// Collapses the findings of a clearance rule into one per layer.
///
/// The kept measurement is the worst one — the smallest gap, the thinnest
/// stroke — and its position comes with it, so the row still points at the
/// place to look. Ordering inside a group does not matter: a smaller
/// measurement always wins.
fn aggregate(findings: Vec<Finding>) -> Vec<Finding> {
    let mut result: Vec<Finding> = Vec::with_capacity(findings.len());
    let mut at: BTreeMap<(String, String), usize> = BTreeMap::new();
    for finding in findings {
        if !AGGREGATED_RULES.contains(&finding.rule.as_str()) {
            result.push(finding);
            continue;
        }
        let key = (finding.rule.clone(), finding.layer.clone());
        let Some(&position) = at.get(&key) else {
            at.insert(key, result.len());
            result.push(finding);
            continue;
        };
        let kept = &mut result[position];
        kept.count += finding.count;
        if finding.measured_nm < kept.measured_nm {
            kept.measured_nm = finding.measured_nm;
            kept.limit_nm = finding.limit_nm;
            kept.position_nm = finding.position_nm;
        }
        if finding.severity > kept.severity {
            kept.severity = finding.severity;
        }
    }
    result
}

fn copper_layers(board: &Board) -> usize {
    board
        .layers
        .iter()
        .filter(|layer| layer.kind == LayerKind::Copper)
        .count()
}

fn pad_radius(shape: &etcharion_model::ApertureShape) -> Option<i64> {
    use etcharion_model::ApertureShape;
    match shape {
        ApertureShape::Circle { diameter } => Some(diameter.get() / 2),
        ApertureShape::Rectangle { width, height }
        | ApertureShape::Obround { width, height }
        | ApertureShape::RoundedRectangle { width, height, .. } => {
            Some(width.get().min(height.get()) / 2)
        }
        ApertureShape::Polygon { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Unsupported => None,
    }
}

fn side_key(side: LayerSide) -> u8 {
    match side {
        LayerSide::Top => 0,
        LayerSide::Bottom => 1,
        LayerSide::Inner => 2,
        LayerSide::None => 3,
    }
}

fn bounds_of(points: &[Point]) -> Option<etcharion_model::BBox> {
    let first = points.first().copied()?;
    let (mut min_x, mut min_y) = (first.x, first.y);
    let (mut max_x, mut max_y) = (first.x, first.y);
    for point in points {
        min_x = Nm::new(min_x.get().min(point.x.get()));
        min_y = Nm::new(min_y.get().min(point.y.get()));
        max_x = Nm::new(max_x.get().max(point.x.get()));
        max_y = Nm::new(max_y.get().max(point.y.get()));
    }
    etcharion_model::BBox::new(Point::new(min_x, min_y), Point::new(max_x, max_y)).ok()
}

/// Whether any point of `inner` lies inside `outer`.
fn ring_inside(inner: &[Point], outer: &[Point]) -> bool {
    inner.iter().any(|point| point_in_ring(*point, outer))
}

fn point_in_ring(point: Point, ring: &[Point]) -> bool {
    let x = point.x.get() as f64;
    let y = point.y.get() as f64;
    let mut inside = false;
    let mut previous = ring.last().copied();
    for current in ring {
        if let Some(previous) = previous {
            let (xi, yi) = (current.x.get() as f64, current.y.get() as f64);
            let (xj, yj) = (previous.x.get() as f64, previous.y.get() as f64);
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                inside = !inside;
            }
        }
        previous = Some(*current);
    }
    inside
}

/// Smallest distance between two point rings.
fn ring_distance_between(left: &[Point], right: &[Point]) -> Option<i64> {
    if left.is_empty() || right.is_empty() {
        return None;
    }
    let mut best = i64::MAX;
    for (a, b) in &segments(left) {
        for (c, d) in &segments(right) {
            best = best.min(segment_distance(*a, *b, *c, *d));
        }
    }
    (best != i64::MAX).then_some(best)
}

fn mm(nm: i64) -> String {
    format!("{:.4}", nm as f64 / 1_000_000.0)
}

/// Convenience wrapper used by tests and the CLI.
#[must_use]
pub fn point(x_mm: f64, y_mm: f64) -> Point {
    Point::new(
        Nm::new((x_mm * 1_000_000.0) as i64),
        Nm::new((y_mm * 1_000_000.0) as i64),
    )
}

/// One copper object's box, for the pair search.
struct Candidate {
    envelope: rstar::AABB<[f64; 2]>,
    object: u32,
}

impl rstar::RTreeObject for Candidate {
    type Envelope = rstar::AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

/// One boundary segment of a pour, outer ring or hole.
struct PourSegment {
    envelope: rstar::AABB<[f64; 2]>,
    a: Point,
    b: Point,
    object: u32,
}

impl rstar::RTreeObject for PourSegment {
    type Envelope = rstar::AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

fn ring_segments(ring: &[Point]) -> Vec<(Point, Point)> {
    if ring.len() < 2 {
        return Vec::new();
    }
    let mut result = Vec::with_capacity(ring.len());
    for index in 0..ring.len() {
        result.push((ring[index], ring[(index + 1) % ring.len()]));
    }
    result
}

fn box_distance(left: etcharion_model::BBox, right: etcharion_model::BBox) -> i64 {
    let dx = (right.min().x.get() - left.max().x.get())
        .max(left.min().x.get() - right.max().x.get())
        .max(0);
    let dy = (right.min().y.get() - left.max().y.get())
        .max(left.min().y.get() - right.max().y.get())
        .max(0);
    dx.max(dy)
}

/// The outline of an object, with a flash expanded into its aperture.
///
/// A flash is stored as its centre, so using the raw points would compare two
/// centres and overstate the gap by the pad size — the exact opposite of what a
/// spacing rule is for.
fn object_ring(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) -> Vec<etcharion_model::Point> {
    if object.kind != ObjectKind::Flash {
        return layer.object_points(object).to_vec();
    }
    let Some(centre) = layer.object_points(object).first().copied() else {
        return Vec::new();
    };
    let Some(aperture) = layer.apertures.get(&object.aperture) else {
        return Vec::new();
    };
    let Some(rings) = aperture.shape.outline() else {
        return Vec::new();
    };
    rings
        .into_iter()
        .next()
        .map(|ring| {
            ring.into_iter()
                .map(|offset| etcharion_model::Point::new(centre.x + offset.x, centre.y + offset.y))
                .collect()
        })
        .unwrap_or_default()
}

/// Smallest distance between two objects' outlines.
fn ring_distance(
    layer: &etcharion_model::Layer,
    left: &etcharion_model::GraphicObject,
    right: &etcharion_model::GraphicObject,
) -> Option<i64> {
    let left_points = object_ring(layer, left);
    let right_points = object_ring(layer, right);
    if left_points.is_empty() || right_points.is_empty() {
        return None;
    }

    let mut best = i64::MAX;
    let left_segments = segments(&left_points);
    let right_segments = segments(&right_points);

    for (a, b) in &left_segments {
        for (c, d) in &right_segments {
            let distance = segment_distance(*a, *b, *c, *d);
            if distance < best {
                best = distance;
            }
        }
    }

    if best == i64::MAX {
        return None;
    }
    // A stroke has a body: two centrelines half a width apart are touching.
    let reach = left.width.get() / 2 + right.width.get() / 2;
    Some((best - reach).max(0))
}

fn segments(
    points: &[etcharion_model::Point],
) -> Vec<(etcharion_model::Point, etcharion_model::Point)> {
    if points.len() == 1 {
        return vec![(points[0], points[0])];
    }
    points.windows(2).map(|pair| (pair[0], pair[1])).collect()
}

fn segment_distance(
    a: etcharion_model::Point,
    b: etcharion_model::Point,
    c: etcharion_model::Point,
    d: etcharion_model::Point,
) -> i64 {
    let mut best = i64::MAX;
    for (start, end, point) in [(a, b, c), (a, b, d), (c, d, a), (c, d, b)] {
        let distance = point_segment_distance(point, start, end);
        if distance < best {
            best = distance;
        }
    }
    if segments_intersect(a, b, c, d) {
        return 0;
    }
    best
}

fn point_segment_distance(
    point: etcharion_model::Point,
    start: etcharion_model::Point,
    end: etcharion_model::Point,
) -> i64 {
    let px = point.x.get() as f64;
    let py = point.y.get() as f64;
    let ax = start.x.get() as f64;
    let ay = start.y.get() as f64;
    let bx = end.x.get() as f64;
    let by = end.y.get() as f64;

    let dx = bx - ax;
    let dy = by - ay;
    let length_squared = dx * dx + dy * dy;
    if length_squared <= f64::EPSILON {
        return (px - ax).hypot(py - ay) as i64;
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / length_squared).clamp(0.0, 1.0);
    let cx = ax + t * dx;
    let cy = ay + t * dy;
    (px - cx).hypot(py - cy) as i64
}

fn segments_intersect(
    a: etcharion_model::Point,
    b: etcharion_model::Point,
    c: etcharion_model::Point,
    d: etcharion_model::Point,
) -> bool {
    let orient =
        |p: etcharion_model::Point, q: etcharion_model::Point, r: etcharion_model::Point| -> i128 {
            let value = (i128::from(q.x.get()) - i128::from(p.x.get()))
                * (i128::from(r.y.get()) - i128::from(p.y.get()))
                - (i128::from(q.y.get()) - i128::from(p.y.get()))
                    * (i128::from(r.x.get()) - i128::from(p.x.get()));
            value.signum()
        };
    orient(a, b, c) * orient(a, b, d) < 0 && orient(c, d, a) * orient(c, d, b) < 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, Layer, LayerSide};

    fn profile() -> Profile {
        Profile::built_in("jlcpcb").unwrap()
    }

    #[test]
    fn profiles_load() {
        for id in Profile::available() {
            let profile = Profile::built_in(id).unwrap();
            assert!(profile.trace_width_nm > 0);
            assert!(profile.drill_min_nm > 0);
        }
        assert!(Profile::built_in("nope").is_err());
    }

    #[test]
    fn a_narrow_trace_is_reported() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(50_000),
            &[point(0.0, 0.0), point(5.0, 0.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let report = run(&board, &profile());
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule == "copper.trace_width")
            .unwrap();
        assert_eq!(finding.measured_nm, 50_000);
        assert_eq!(finding.severity, Severity::Error);
    }

    #[test]
    fn a_wide_trace_is_not_reported() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(500_000),
            &[point(0.0, 0.0), point(5.0, 0.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let report = run(&board, &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "copper.trace_width")
        );
    }

    #[test]
    fn a_small_drill_is_reported() {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(100_000),
                },
            },
        );
        layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
        let mut board = Board::new();
        board.push(layer);

        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "drill.diameter")
        );
    }

    #[test]
    fn copper_near_the_edge_is_reported() {
        let mut outline = Layer::new("edge", LayerKind::Outline, LayerSide::None);
        outline.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[
                point(0.0, 0.0),
                point(10.0, 0.0),
                point(10.0, 10.0),
                point(0.0, 10.0),
            ],
            &[],
        );
        let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        copper.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.1, 5.0), point(5.0, 5.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(outline);
        board.push(copper);

        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "copper.copper_to_edge"),
            "{:?}",
            report.findings
        );
    }

    fn close_pair() -> Board {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 0.0), point(5.0, 0.0)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 0.25), point(5.0, 0.25)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn same_net_copper_is_not_a_clearance_violation() {
        let mut nets = NetMap::new();
        nets.insert((0, 0), 7);
        nets.insert((0, 1), 7);

        let report = run_with_nets(&close_pair(), &profile(), Some(&nets));
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "copper.spacing")
        );
    }

    #[test]
    fn different_nets_still_report_clearance() {
        let mut nets = NetMap::new();
        nets.insert((0, 0), 7);
        nets.insert((0, 1), 8);

        let report = run_with_nets(&close_pair(), &profile(), Some(&nets));
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "copper.spacing")
        );
    }

    fn pad_and_drill(drill_nm: i64) -> Board {
        let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

        let mut drill = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(drill_nm),
                },
            },
        );
        drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);

        let mut board = Board::new();
        board.push(copper);
        board.push(drill);
        board
    }

    fn mask_and_copper(mask_diameter_nm: i64) -> Board {
        let mut copper = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);

        let mut mask = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
        mask.apertures.insert(
            11,
            Aperture {
                code: 11,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(mask_diameter_nm),
                },
            },
        );
        mask.add_object(ObjectKind::Flash, 11, Nm::ZERO, &[point(1.0, 1.0)], &[]);

        let mut board = Board::new();
        board.push(copper);
        board.push(mask);
        board
    }

    #[test]
    fn a_mask_opening_far_larger_than_the_pad_is_reported() {
        // 1.5 mm opening over a 1.0 mm pad is 0.25 mm per side against a
        // 0.20 mm maximum.
        let report = run(&mask_and_copper(1_500_000), &profile());
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule == "mask.expansion")
            .expect("mask finding");
        assert_eq!(finding.measured_nm, 250_000);
        assert_eq!(finding.limit_nm, 200_000);
        assert!(finding.message.contains("larger"));
    }

    #[test]
    fn a_mask_opening_inside_the_range_is_not_reported() {
        // 1.2 mm over a 1.0 mm pad is 0.10 mm per side: legal, so silent.
        let report = run(&mask_and_copper(1_200_000), &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "mask.expansion")
        );
    }

    #[test]
    fn a_mask_opening_below_a_profile_minimum_is_reported() {
        let mut tight = profile();
        tight.mask_expansion_min_nm = 50_000;
        let report = run(&mask_and_copper(1_020_000), &tight);
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule == "mask.expansion")
            .expect("mask finding");
        assert_eq!(finding.measured_nm, 10_000);
        assert_eq!(finding.limit_nm, 50_000);
        assert!(finding.message.contains("smaller"));
    }

    #[test]
    fn a_thin_silkscreen_stroke_is_reported() {
        let mut silk = Layer::new("F.Silk", LayerKind::Silkscreen, LayerSide::Top);
        silk.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(0.0, 0.0), point(2.0, 0.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(silk);
        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "silkscreen.min_width")
        );
    }

    #[test]
    fn silkscreen_over_an_opening_is_reported() {
        let mut board = mask_and_copper(1_200_000);
        let mut silk = Layer::new("F.Silk", LayerKind::Silkscreen, LayerSide::Top);
        silk.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.5, 1.0), point(1.5, 1.0)],
            &[],
        );
        board.push(silk);
        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "silkscreen.pad_clearance"),
            "{:?}",
            report.findings
        );
    }

    #[test]
    fn silkscreen_away_from_opening_is_not_reported() {
        let mut board = mask_and_copper(1_200_000);
        let mut silk = Layer::new("F.Silk", LayerKind::Silkscreen, LayerSide::Top);
        silk.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(5.0, 5.0), point(6.0, 5.0)],
            &[],
        );
        board.push(silk);
        let report = run(&board, &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "silkscreen.pad_clearance")
        );
    }

    fn component_board() -> Board {
        use etcharion_model::Component;

        let mut outline = Layer::new("outline", LayerKind::Outline, LayerSide::None);
        outline.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[
                point(0.0, 0.0),
                point(20.0, 0.0),
                point(20.0, 20.0),
                point(0.0, 20.0),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(outline);
        let mut component = Component::new(
            "R1",
            "10k",
            "R0402",
            LayerSide::Top,
            point(5.0, 5.0),
            etcharion_model::Deg::ZERO,
        );
        component.reference = "R1".to_owned();
        board.components.push(component);
        board
    }

    #[test]
    fn a_duplicate_reference_is_reported() {
        let mut board = component_board();
        let mut copy = board.components[0].clone();
        copy.position = point(8.0, 8.0);
        board.components.push(copy);
        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "assembly.reference")
        );
    }

    #[test]
    fn a_component_outside_the_outline_is_reported() {
        let mut board = component_board();
        board.components[0].position = point(30.0, 5.0);
        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "assembly.component_outside")
        );
    }

    #[test]
    fn a_component_without_value_is_reported() {
        let mut board = component_board();
        board.components[0].value.clear();
        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "assembly.missing")
        );
    }

    #[test]
    fn a_placed_component_passes_assembly() {
        let report = run(&component_board(), &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule.starts_with("assembly."))
        );
    }

    #[test]
    fn a_deep_narrow_drill_is_reported() {
        let mut board = pad_and_drill(150_000);
        board
            .stackup
            .layers
            .push(etcharion_model::StackupLayer::dielectric(
                "core", 1_600_000, "FR-4",
            ));
        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "via.aspect_ratio")
        );
    }

    #[test]
    fn a_shallow_drill_is_not_reported() {
        let mut board = pad_and_drill(400_000);
        board
            .stackup
            .layers
            .push(etcharion_model::StackupLayer::dielectric(
                "core", 1_600_000, "FR-4",
            ));
        let report = run(&board, &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "via.aspect_ratio")
        );
    }

    #[test]
    fn two_close_mask_openings_are_reported() {
        let mut layer = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        // 1.0 mm openings 1.05 mm apart leave a 0.05 mm web.
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(2.05, 1.0)], &[]);
        let mut board = Board::new();
        board.push(layer);
        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "mask.bridging")
        );
    }

    #[test]
    fn overlapping_mask_openings_are_one_opening() {
        // Two openings 0.9 mm apart with a 1.0 mm diameter overlap: there is no
        // web to print, and the reference engine calls the pair one opening.
        let mut layer = Layer::new("F.Mask", LayerKind::SolderMask, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.9, 1.0)], &[]);
        let mut board = Board::new();
        board.push(layer);
        let report = run(&board, &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "mask.bridging")
        );
    }

    #[test]
    fn two_close_drills_are_reported() {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(400_000),
                },
            },
        );
        layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.0, 1.0)], &[]);
        layer.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[point(1.5, 1.0)], &[]);
        let mut board = Board::new();
        board.push(layer);
        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "drill.hole_to_hole")
        );
    }

    #[test]
    fn a_thin_annular_ring_is_reported() {
        let report = run(&pad_and_drill(800_000), &profile());
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule == "drill.annular_ring")
            .expect("annular finding");
        assert_eq!(finding.measured_nm, 100_000);
        assert_eq!(finding.limit_nm, 180_000);
    }

    #[test]
    fn a_wide_annular_ring_is_not_reported() {
        let report = run(&pad_and_drill(500_000), &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "drill.annular_ring")
        );
    }

    fn pour_and_trace(trace_x: f64, same_net: bool) -> (Board, NetMap) {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                point(0.0, 0.0),
                point(10.0, 0.0),
                point(10.0, 10.0),
                point(0.0, 10.0),
            ],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(trace_x, 5.0), point(trace_x + 2.0, 5.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut nets = NetMap::new();
        if same_net {
            nets.insert((0, 0), 7);
            nets.insert((0, 1), 7);
        }
        (board, nets)
    }

    #[test]
    fn a_trace_close_to_a_pour_is_reported() {
        let (board, nets) = pour_and_trace(10.1, false);
        let report = run_with_nets(&board, &profile(), Some(&nets));
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule == "copper.pour_spacing")
            .expect("pour spacing finding");
        assert_eq!(finding.measured_nm, 50_000);
    }

    #[test]
    fn a_same_net_trace_in_a_pour_is_not_reported() {
        let (board, nets) = pour_and_trace(10.1, true);
        let report = run_with_nets(&board, &profile(), Some(&nets));
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "copper.spacing")
        );
    }

    fn two_pours(gap_mm: f64) -> Board {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                point(0.0, 0.0),
                point(10.0, 0.0),
                point(10.0, 10.0),
                point(0.0, 10.0),
            ],
            &[],
        );
        let start = 10.0 + gap_mm;
        layer.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                point(start, 0.0),
                point(start + 10.0, 0.0),
                point(start + 10.0, 10.0),
                point(start, 10.0),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    #[test]
    fn two_close_pours_are_reported() {
        let report = run(&two_pours(0.05), &profile());
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule == "copper.pour_spacing")
            .expect("pour spacing finding");
        assert_eq!(finding.measured_nm, 50_000);
        assert!(finding.message.contains("pours"));
    }

    #[test]
    fn two_pours_on_the_same_net_are_not_reported() {
        let board = two_pours(0.05);
        let mut nets = NetMap::new();
        nets.insert((0, 0), 7);
        nets.insert((0, 1), 7);
        let report = run_with_nets(&board, &profile(), Some(&nets));
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "copper.pour_spacing")
        );
    }

    #[test]
    fn two_pours_with_space_are_not_reported() {
        let report = run(&two_pours(0.2), &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "copper.pour_spacing")
        );
    }

    #[test]
    fn a_trace_away_from_a_pour_is_not_reported() {
        let (board, nets) = pour_and_trace(12.0, false);
        let report = run_with_nets(&board, &profile(), Some(&nets));
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "copper.pour_spacing")
        );
    }

    #[test]
    fn two_close_traces_are_reported() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 0.0), point(5.0, 0.0)],
            &[],
        );
        // Centrelines 0.25 mm apart, strokes 0.2 mm: 0.05 mm of copper gap.
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 0.25), point(5.0, 0.25)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let report = run(&board, &profile());
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule == "copper.spacing")
            .expect("spacing finding");
        assert_eq!(finding.measured_nm, 50_000);
    }

    #[test]
    fn well_spaced_traces_are_not_reported() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 0.0), point(5.0, 0.0)],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[point(0.0, 2.0), point(5.0, 2.0)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);

        let report = run(&board, &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "copper.spacing")
        );
    }

    #[test]
    fn the_report_is_deterministic_and_serialises() {
        let mut layer = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        for index in 0..5 {
            layer.add_object(
                ObjectKind::Trace,
                0,
                Nm::new(50_000),
                &[point(index as f64, 0.0), point(index as f64 + 1.0, 0.0)],
                &[],
            );
        }
        let mut board = Board::new();
        board.push(layer);

        let first = run(&board, &profile());
        let second = run(&board, &profile());
        assert_eq!(first, second);
        assert!(first.to_json().unwrap().contains("copper.trace_width"));
        assert!(first.to_markdown().contains("DFM report"));
    }

    #[test]
    fn a_waiver_removes_a_finding_from_the_counts() {
        let mut report = Report {
            profile: "test".to_owned(),
            findings: vec![Finding {
                rule: "copper.spacing".to_owned(),
                severity: Severity::Error,
                count: 1,
                layer: "F.CU".to_owned(),
                measured_nm: 50_000,
                limit_nm: 100_000,
                position_nm: [1_000_000, 2_000_000],
                message: "close".to_owned(),
            }],
            waived: Vec::new(),
        };
        report.apply_waivers(&[Waiver {
            rule: "copper.spacing".to_owned(),
            layer: Some("F.CU".to_owned()),
            position_mm: Some([1.0, 2.0]),
            reason: Some("accepted by the fab".to_owned()),
        }]);
        assert_eq!(report.count(Severity::Error), 0);
        assert_eq!(report.waived_count(), 1);
        // The measurement is untouched.
        assert_eq!(report.findings[0].measured_nm, 50_000);
    }

    #[test]
    fn a_waiver_for_another_layer_does_not_apply() {
        let mut report = Report {
            profile: "test".to_owned(),
            findings: vec![Finding {
                rule: "copper.spacing".to_owned(),
                severity: Severity::Error,
                count: 1,
                layer: "F.CU".to_owned(),
                measured_nm: 50_000,
                limit_nm: 100_000,
                position_nm: [1_000_000, 2_000_000],
                message: "close".to_owned(),
            }],
            waived: Vec::new(),
        };
        report.apply_waivers(&[Waiver {
            rule: "copper.spacing".to_owned(),
            layer: Some("B.CU".to_owned()),
            position_mm: None,
            reason: None,
        }]);
        assert_eq!(report.count(Severity::Error), 1);
        assert_eq!(report.waived_count(), 0);
    }
}
