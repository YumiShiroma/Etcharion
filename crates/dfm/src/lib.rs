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

const JLCPCB: &str = include_str!("../profiles/jlcpcb.json");
const REZONIT: &str = include_str!("../profiles/rezonit.json");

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

/// One fabrication limit set.
#[derive(Clone, Debug, Deserialize)]
pub struct Profile {
    /// Identifier, used on the command line.
    pub id: String,
    /// Human name.
    pub name: String,
    /// Minimum trace width.
    pub trace_width_nm: i64,
    /// Minimum copper distance to the board edge.
    pub copper_to_edge_nm: i64,
    /// Minimum copper-to-copper spacing.
    #[serde(default)]
    pub spacing_nm: i64,
    /// Smallest drill on a one- or two-layer board.
    pub drill_min_nm: i64,
    /// Smallest drill on a multilayer board, where the process is finer.
    #[serde(default)]
    pub drill_min_nm_multilayer: Option<i64>,
    /// Largest drill the process can make.
    pub drill_max_nm: i64,
    /// Smallest laser-drilled microvia.
    #[serde(default)]
    pub microvia_min_nm: Option<i64>,
    /// Largest laser-drilled microvia.
    #[serde(default)]
    pub microvia_max_nm: Option<i64>,
    /// Smallest board, as width and height.
    pub board_min_nm: [i64; 2],
    /// Largest board, as width and height.
    pub board_max_nm: [i64; 2],
    /// Minimum annular ring, the copper web around a drilled hole.
    #[serde(default)]
    pub annular_nm: i64,
    /// Largest board thickness divided by drill diameter.
    #[serde(default)]
    pub aspect_max: f32,
    /// Minimum mask opening beyond the copper pad.
    #[serde(default)]
    pub mask_expansion_nm: i64,
    /// Minimum silkscreen stroke width.
    #[serde(default)]
    pub silkscreen_width_nm: i64,
    /// Clearance between silkscreen and a mask opening.
    #[serde(default)]
    pub silkscreen_clearance_nm: i64,
    /// Minimum web between two solder-mask openings.
    #[serde(default)]
    pub mask_web_nm: i64,
    /// Minimum copper web between two drilled holes.
    #[serde(default)]
    pub hole_spacing_nm: i64,
}

impl Profile {
    /// Loads a built-in profile by identifier.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::UnknownProfile`] for anything but the built-ins.
    pub fn built_in(id: &str) -> Result<Self, DfmError> {
        let text = match id.to_ascii_lowercase().as_str() {
            "jlcpcb" => JLCPCB,
            "rezonit" => REZONIT,
            other => return Err(DfmError::UnknownProfile(other.to_owned())),
        };
        serde_json::from_str(text).map_err(|error| DfmError::Profile(error.to_string()))
    }

    /// Lists the built-in profiles.
    #[must_use]
    pub fn available() -> &'static [&'static str] {
        &["jlcpcb", "rezonit"]
    }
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
        text.push_str("\n| Rule | Severity | Layer | Measured | Limit | Position |\n|---|---|---|---:|---:|---|\n");
        for finding in &self.findings {
            text.push_str(&format!(
                "| {} | {:?} | {} | {} mm | {} mm | {:.3}, {:.3} |\n",
                finding.rule,
                finding.severity,
                finding.layer,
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
    let mut findings = Vec::new();
    check_board_size(board, profile, &mut findings);
    check_trace_width(board, profile, &mut findings);
    check_drills(board, profile, &mut findings);
    check_aspect(board, profile, &mut findings);
    check_annular(board, profile, &mut findings);
    check_mask_expansion(board, profile, &mut findings);
    check_silkscreen_width(board, profile, &mut findings);
    check_silkscreen_over_pad(board, profile, &mut findings);
    check_mask_web(board, profile, &mut findings);
    check_hole_spacing(board, profile, &mut findings);
    check_assembly(board, &mut findings);
    check_copper_to_edge(board, profile, &mut findings);
    check_spacing(board, profile, nets, &mut findings);
    check_region_spacing(board, profile, nets, &mut findings);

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

fn check_board_size(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let Some(bounds) = board.bounds() else {
        return;
    };
    let width = bounds.width().get();
    let height = bounds.height().get();
    let [minimum_width, minimum_height] = profile.board_min_nm;
    let [maximum_width, maximum_height] = profile.board_max_nm;

    if width < minimum_width || height < minimum_height {
        findings.push(Finding {
            rule: "board.size".to_owned(),
            severity: Severity::Error,
            layer: String::new(),
            measured_nm: width.min(height),
            limit_nm: minimum_width.min(minimum_height),
            position_nm: [bounds.min().x.get(), bounds.min().y.get()],
            message: "board is smaller than the profile accepts".to_owned(),
        });
    }
    if width > maximum_width || height > maximum_height {
        findings.push(Finding {
            rule: "board.size".to_owned(),
            severity: Severity::Error,
            layer: String::new(),
            measured_nm: width.max(height),
            limit_nm: maximum_width.max(maximum_height),
            position_nm: [bounds.min().x.get(), bounds.min().y.get()],
            message: "board is larger than the profile accepts".to_owned(),
        });
    }
}

fn check_trace_width(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    for layer in &board.layers {
        if layer.kind != LayerKind::Copper {
            continue;
        }
        for object in &layer.objects {
            if !matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
                continue;
            }
            if object.width.get() == 0 || object.width.get() >= profile.trace_width_nm {
                continue;
            }
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            findings.push(Finding {
                rule: "copper.trace_width".to_owned(),
                severity: Severity::Error,
                layer: layer.name.clone(),
                measured_nm: object.width.get(),
                limit_nm: profile.trace_width_nm,
                position_nm: [point.x.get(), point.y.get()],
                message: "trace is narrower than the profile minimum".to_owned(),
            });
        }
    }
}

fn copper_layers(board: &Board) -> usize {
    board
        .layers
        .iter()
        .filter(|layer| layer.kind == LayerKind::Copper)
        .count()
}

fn check_drills(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    for layer in &board.layers {
        if layer.kind != LayerKind::Drill {
            continue;
        }
        for object in &layer.objects {
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                continue;
            };
            let diameter = match aperture.shape {
                etcharion_model::ApertureShape::Circle { diameter } => diameter.get(),
                _ => continue,
            };
            let minimum = if copper_layers(board) >= 4 {
                profile
                    .drill_min_nm_multilayer
                    .unwrap_or(profile.drill_min_nm)
            } else {
                profile.drill_min_nm
            };
            // A hole that small can only be laser-drilled; the reference has a
            // separate microvia rule validated by surface finish, which this
            // build does not model. Reporting it as information keeps a real
            // microvia from looking like a broken mechanical drill.
            if copper_layers(board) >= 4
                && let (Some(low), Some(high)) = (profile.microvia_min_nm, profile.microvia_max_nm)
                && (low..=high).contains(&diameter)
            {
                if let Some(point) = layer.object_points(object).first() {
                    findings.push(Finding {
                        rule: "drill.microvia".to_owned(),
                        severity: Severity::Info,
                        layer: layer.name.clone(),
                        measured_nm: diameter,
                        limit_nm: low,
                        position_nm: [point.x.get(), point.y.get()],
                        message: "microvia-sized drill; laser drilling required".to_owned(),
                    });
                }
                continue;
            }

            let (limit, severity, message) = if diameter < minimum {
                (
                    minimum,
                    Severity::Error,
                    "drill is smaller than the profile minimum",
                )
            } else if diameter > profile.drill_max_nm {
                (
                    profile.drill_max_nm,
                    Severity::Error,
                    "drill is larger than the profile maximum",
                )
            } else {
                continue;
            };
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            findings.push(Finding {
                rule: "drill.diameter".to_owned(),
                severity,
                layer: layer.name.clone(),
                measured_nm: diameter,
                limit_nm: limit,
                position_nm: [point.x.get(), point.y.get()],
                message: message.to_owned(),
            });
        }
    }
}

/// Board thickness divided by drill diameter.
///
/// A deep, narrow hole cannot be plated reliably. The rule reports the drill
/// against the smallest diameter the profile's aspect limit allows, so the
/// finding points at a hole the user can change rather than at a ratio.
fn check_aspect(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    if profile.aspect_max <= 0.0 {
        return;
    }
    let thickness = match board.stackup.total_thickness().get() {
        0 => 1_600_000,
        value => value,
    };
    let minimum = (thickness as f64 / f64::from(profile.aspect_max)).round() as i64;

    for layer in &board.layers {
        if layer.kind != LayerKind::Drill {
            continue;
        }
        for object in &layer.objects {
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                continue;
            };
            let diameter = match aperture.shape {
                etcharion_model::ApertureShape::Circle { diameter } => diameter.get(),
                _ => continue,
            };
            if diameter >= minimum {
                continue;
            }
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            findings.push(Finding {
                rule: "drill.aspect_ratio".to_owned(),
                severity: Severity::Error,
                layer: layer.name.clone(),
                measured_nm: diameter,
                limit_nm: minimum,
                position_nm: [point.x.get(), point.y.get()],
                message: "drill is too deep for its diameter".to_owned(),
            });
        }
    }
}

/// Minimum copper web between a drilled hole and its pad.
///
/// Pads and drills share a centre in every format this build reads, so the rule
/// is a lookup by position rather than a containment test. A pad whose shape
/// has no single radius — a polygon, an outline, a macro — is skipped instead of
/// guessed at.
fn check_annular(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    if profile.annular_nm <= 0 {
        return;
    }

    let mut pads: BTreeMap<(i64, i64), Vec<(usize, usize)>> = BTreeMap::new();
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind != LayerKind::Copper {
            continue;
        }
        for (object_index, object) in layer.objects.iter().enumerate() {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            if let Some(point) = layer.object_points(object).first() {
                pads.entry((point.x.get(), point.y.get()))
                    .or_default()
                    .push((layer_index, object_index));
            }
        }
    }

    for layer in &board.layers {
        if layer.kind != LayerKind::Drill {
            continue;
        }
        for object in &layer.objects {
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            let Some(drill) = layer.apertures.get(&object.aperture) else {
                continue;
            };
            let drill_radius = match drill.shape {
                etcharion_model::ApertureShape::Circle { diameter } => diameter.get() / 2,
                _ => continue,
            };
            let Some(candidates) = pads.get(&(point.x.get(), point.y.get())) else {
                continue;
            };
            for (layer_index, object_index) in candidates {
                let copper = &board.layers[*layer_index];
                let Some(pad) = copper.objects.get(*object_index) else {
                    continue;
                };
                let Some(aperture) = copper.apertures.get(&pad.aperture) else {
                    continue;
                };
                let Some(pad_radius) = pad_radius(&aperture.shape) else {
                    continue;
                };
                let annular = pad_radius - drill_radius;
                if annular >= profile.annular_nm {
                    continue;
                }
                findings.push(Finding {
                    rule: "annular.ring".to_owned(),
                    severity: Severity::Error,
                    layer: copper.name.clone(),
                    measured_nm: annular.max(0),
                    limit_nm: profile.annular_nm,
                    position_nm: [point.x.get(), point.y.get()],
                    message: "annular ring is narrower than the profile allows".to_owned(),
                });
            }
        }
    }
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

/// Minimum mask opening beyond the copper pad it exposes.
///
/// A mask opening and its pad share a centre in the formats read here. A mask
/// opening with no copper under it is intentional (a test point, a fiducial)
/// and is skipped.
fn check_mask_expansion(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    if profile.mask_expansion_nm <= 0 {
        return;
    }
    let mut pads: BTreeMap<(u8, i64, i64), i64> = BTreeMap::new();
    for layer in &board.layers {
        if layer.kind != LayerKind::Copper {
            continue;
        }
        for object in &layer.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                continue;
            };
            let Some(radius) = pad_radius(&aperture.shape) else {
                continue;
            };
            pads.entry((side_key(layer.side), point.x.get(), point.y.get()))
                .and_modify(|current| *current = (*current).max(radius))
                .or_insert(radius);
        }
    }

    for layer in &board.layers {
        if layer.kind != LayerKind::SolderMask {
            continue;
        }
        for object in &layer.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                continue;
            };
            let Some(mask_radius) = pad_radius(&aperture.shape) else {
                continue;
            };
            let Some(pad_radius) = pads.get(&(side_key(layer.side), point.x.get(), point.y.get()))
            else {
                continue;
            };
            let expansion = mask_radius - pad_radius;
            if expansion >= profile.mask_expansion_nm {
                continue;
            }
            findings.push(Finding {
                rule: "mask.expansion".to_owned(),
                severity: Severity::Warning,
                layer: layer.name.clone(),
                measured_nm: expansion.max(0),
                limit_nm: profile.mask_expansion_nm,
                position_nm: [point.x.get(), point.y.get()],
                message: "solder-mask opening is too close to the pad".to_owned(),
            });
        }
    }
}

/// Thin silkscreen strokes are not printed reliably.
fn check_silkscreen_width(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    if profile.silkscreen_width_nm <= 0 {
        return;
    }
    for layer in &board.layers {
        if layer.kind != LayerKind::Silkscreen {
            continue;
        }
        for object in &layer.objects {
            if !matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
                continue;
            }
            if object.width.get() >= profile.silkscreen_width_nm {
                continue;
            }
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            findings.push(Finding {
                rule: "silkscreen.width".to_owned(),
                severity: Severity::Warning,
                layer: layer.name.clone(),
                measured_nm: object.width.get(),
                limit_nm: profile.silkscreen_width_nm,
                position_nm: [point.x.get(), point.y.get()],
                message: "silkscreen stroke is thinner than the profile allows".to_owned(),
            });
        }
    }
}

/// Silkscreen must not touch exposed copper.
///
/// Mask openings are indexed by box and queried with the silkscreen box, then
/// the exact outline distance decides. A silkscreen object is reported once,
/// at its first point.
fn check_silkscreen_over_pad(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    use rstar::{RTree, RTreeObject};

    struct Opening {
        envelope: rstar::AABB<[f64; 2]>,
        ring: Vec<Point>,
    }
    impl RTreeObject for Opening {
        type Envelope = rstar::AABB<[f64; 2]>;
        fn envelope(&self) -> Self::Envelope {
            self.envelope
        }
    }

    let mut openings: BTreeMap<u8, Vec<Opening>> = BTreeMap::new();
    for layer in &board.layers {
        if layer.kind != LayerKind::SolderMask {
            continue;
        }
        for object in &layer.objects {
            let ring = object_ring(layer, object);
            if ring.len() < 2 {
                continue;
            }
            let Some(bounds) = bounds_of(&ring) else {
                continue;
            };
            openings
                .entry(side_key(layer.side))
                .or_default()
                .push(Opening {
                    envelope: rstar::AABB::from_corners(
                        [
                            bounds.min().x.get() as f64 / 1e6,
                            bounds.min().y.get() as f64 / 1e6,
                        ],
                        [
                            bounds.max().x.get() as f64 / 1e6,
                            bounds.max().y.get() as f64 / 1e6,
                        ],
                    ),
                    ring,
                });
        }
    }
    if openings.is_empty() {
        return;
    }
    let trees = openings
        .into_iter()
        .map(|(side, list)| (side, RTree::bulk_load(list)))
        .collect::<BTreeMap<_, _>>();

    let clearance = profile.silkscreen_clearance_nm;
    for layer in &board.layers {
        if layer.kind != LayerKind::Silkscreen {
            continue;
        }
        let Some(tree) = trees.get(&side_key(layer.side)) else {
            continue;
        };
        for object in &layer.objects {
            let ring = object_ring(layer, object);
            if ring.len() < 2 {
                continue;
            }
            let Some(bounds) = bounds_of(&ring) else {
                continue;
            };
            let delta = clearance as f64 / 1e6;
            let query = rstar::AABB::from_corners(
                [
                    bounds.min().x.get() as f64 / 1e6 - delta,
                    bounds.min().y.get() as f64 / 1e6 - delta,
                ],
                [
                    bounds.max().x.get() as f64 / 1e6 + delta,
                    bounds.max().y.get() as f64 / 1e6 + delta,
                ],
            );
            let mut hit = false;
            for opening in tree.locate_in_envelope_intersecting(query) {
                if ring_distance_between(&ring, &opening.ring).is_some_and(|gap| gap <= clearance)
                    || ring_inside(&ring, &opening.ring)
                {
                    hit = true;
                    break;
                }
            }
            if !hit {
                continue;
            }
            let Some(point) = ring.first() else {
                continue;
            };
            findings.push(Finding {
                rule: "silkscreen.over_pad".to_owned(),
                severity: Severity::Warning,
                layer: layer.name.clone(),
                measured_nm: clearance,
                limit_nm: clearance,
                position_nm: [point.x.get(), point.y.get()],
                message: "silkscreen touches a mask opening".to_owned(),
            });
        }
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

/// Mask openings need a printable web between them.
fn check_mask_web(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    use rstar::RTree;

    let limit_nm = profile.mask_web_nm;
    if limit_nm <= 0 {
        return;
    }
    let limit = limit_nm as f64 / 1e6;

    for layer in &board.layers {
        if layer.kind != LayerKind::SolderMask {
            continue;
        }
        let mut candidates = Vec::new();
        for (index, object) in layer.objects.iter().enumerate() {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            candidates.push(Candidate {
                envelope: rstar::AABB::from_corners(
                    [
                        bounds.min().x.get() as f64 / 1e6,
                        bounds.min().y.get() as f64 / 1e6,
                    ],
                    [
                        bounds.max().x.get() as f64 / 1e6,
                        bounds.max().y.get() as f64 / 1e6,
                    ],
                ),
                object: index as u32,
            });
        }
        if candidates.len() < 2 {
            continue;
        }
        let tree = RTree::bulk_load(candidates);
        for (index, object) in layer.objects.iter().enumerate() {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            let query = rstar::AABB::from_corners(
                [
                    bounds.min().x.get() as f64 / 1e6 - limit,
                    bounds.min().y.get() as f64 / 1e6 - limit,
                ],
                [
                    bounds.max().x.get() as f64 / 1e6 + limit,
                    bounds.max().y.get() as f64 / 1e6 + limit,
                ],
            );
            for other in tree.locate_in_envelope_intersecting(query) {
                if other.object as usize <= index {
                    continue;
                }
                let Some(neighbour) = layer.objects.get(other.object as usize) else {
                    continue;
                };
                let Some(gap) = ring_distance(layer, object, neighbour) else {
                    continue;
                };
                if gap >= limit_nm {
                    continue;
                }
                let position = layer
                    .object_points(object)
                    .first()
                    .copied()
                    .unwrap_or(Point::ORIGIN);
                findings.push(Finding {
                    rule: "mask.web".to_owned(),
                    severity: Severity::Warning,
                    layer: layer.name.clone(),
                    measured_nm: gap,
                    limit_nm,
                    position_nm: [position.x.get(), position.y.get()],
                    message: "mask openings are closer than the profile allows".to_owned(),
                });
            }
        }
    }
}

/// Holes need a copper web between them as well.
fn check_hole_spacing(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let limit_nm = profile.hole_spacing_nm;
    if limit_nm <= 0 {
        return;
    }

    for layer in &board.layers {
        if layer.kind != LayerKind::Drill {
            continue;
        }
        let mut holes = Vec::new();
        for object in &layer.objects {
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                continue;
            };
            let radius = match aperture.shape {
                etcharion_model::ApertureShape::Circle { diameter } => diameter.get() / 2,
                _ => continue,
            };
            holes.push((point.x.get(), point.y.get(), radius));
        }
        for (index, (x, y, radius)) in holes.iter().enumerate() {
            for (other_x, other_y, other_radius) in holes.iter().skip(index + 1) {
                let dx = i128::from(*x) - i128::from(*other_x);
                let dy = i128::from(*y) - i128::from(*other_y);
                let distance = ((dx * dx + dy * dy) as f64).sqrt() as i64;
                let gap = distance - radius - other_radius;
                if gap >= limit_nm {
                    continue;
                }
                findings.push(Finding {
                    rule: "drill.spacing".to_owned(),
                    severity: Severity::Error,
                    layer: layer.name.clone(),
                    measured_nm: gap.max(0),
                    limit_nm,
                    position_nm: [*x, *y],
                    message: "holes are closer than the profile allows".to_owned(),
                });
            }
        }
    }
}

/// Assembly sanity: unique references, complete rows and placement on the board.
///
/// These checks do not need a profile: a duplicate reference or a component
/// outside the outline is wrong for every fabricator.
fn check_assembly(board: &Board, findings: &mut Vec<Finding>) {
    let mut references: BTreeMap<&str, usize> = BTreeMap::new();
    for component in &board.components {
        *references.entry(component.reference.as_str()).or_default() += 1;
    }
    for (reference, count) in references {
        if count < 2 {
            continue;
        }
        let position = board
            .components
            .iter()
            .find(|component| component.reference == reference)
            .map_or([0, 0], |component| {
                [component.position.x.get(), component.position.y.get()]
            });
        findings.push(Finding {
            rule: "assembly.reference".to_owned(),
            severity: Severity::Error,
            layer: String::new(),
            measured_nm: count as i64,
            limit_nm: 1,
            position_nm: position,
            message: format!("duplicate reference `{reference}`"),
        });
    }

    let bounds = board.bounds();
    for component in &board.components {
        let position = [component.position.x.get(), component.position.y.get()];
        if component.value.trim().is_empty() || component.footprint.trim().is_empty() {
            findings.push(Finding {
                rule: "assembly.missing".to_owned(),
                severity: Severity::Warning,
                layer: format!("{:?}", component.side),
                measured_nm: 0,
                limit_nm: 1,
                position_nm: position,
                message: format!(
                    "component `{}` has no value or footprint",
                    component.reference
                ),
            });
        }
        if let Some(bounds) = bounds
            && !bounds.contains(component.position)
        {
            let dx = (bounds.min().x.get() - component.position.x.get())
                .max(component.position.x.get() - bounds.max().x.get())
                .max(0);
            let dy = (bounds.min().y.get() - component.position.y.get())
                .max(component.position.y.get() - bounds.max().y.get())
                .max(0);
            findings.push(Finding {
                rule: "assembly.outside".to_owned(),
                severity: Severity::Warning,
                layer: format!("{:?}", component.side),
                measured_nm: dx.max(dy),
                limit_nm: 0,
                position_nm: position,
                message: format!(
                    "component `{}` is outside the board outline",
                    component.reference
                ),
            });
        }
    }
}

/// Approximates copper-to-edge with bounding boxes.
///
/// A real clearance needs ring-to-ring distance, which arrives with the
/// clearance rule; a box test is deliberately conservative and cheap.
fn check_copper_to_edge(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    // A panel carries one outline per instance, so the board edge is the union
    // of them, not the first one found.
    let Some(outline) = board
        .layers
        .iter()
        .filter(|layer| layer.kind == LayerKind::Outline)
        .filter_map(|layer| layer.bounds())
        .reduce(|left, right| left.union(&right))
    else {
        return;
    };

    for layer in &board.layers {
        if layer.kind != LayerKind::Copper {
            continue;
        }
        for object in &layer.objects {
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            let inset = [
                bounds.min().x.get() - outline.min().x.get(),
                bounds.min().y.get() - outline.min().y.get(),
                outline.max().x.get() - bounds.max().x.get(),
                outline.max().y.get() - bounds.max().y.get(),
            ];
            let Some(distance) = inset.iter().copied().min() else {
                continue;
            };
            if distance >= profile.copper_to_edge_nm {
                continue;
            }
            findings.push(Finding {
                rule: "copper.to_edge".to_owned(),
                severity: Severity::Error,
                layer: layer.name.clone(),
                measured_nm: distance,
                limit_nm: profile.copper_to_edge_nm,
                position_nm: [bounds.min().x.get(), bounds.min().y.get()],
                message: "copper is closer to the board edge than the profile allows".to_owned(),
            });
        }
    }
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

/// Clearance between a pour boundary and pads or traces.
///
/// Only the boundary is indexed, including holes: a trace inside a pour hole is
/// near the hole ring, which is exactly where the rule should look. Pour-to-pour
/// spacing is not checked yet.
fn check_region_spacing(
    board: &Board,
    profile: &Profile,
    nets: Option<&NetMap>,
    findings: &mut Vec<Finding>,
) {
    use rstar::RTree;

    let limit_nm = profile.spacing_nm;
    if limit_nm <= 0 {
        return;
    }
    let limit = limit_nm as f64 / 1e6;

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind != LayerKind::Copper {
            continue;
        }

        let mut segments = Vec::new();
        for (object_index, object) in layer.objects.iter().enumerate() {
            if object.kind != ObjectKind::Region {
                continue;
            }
            let mut rings = vec![layer.object_points(object).to_vec()];
            rings.extend(layer.object_holes(object).map(<[Point]>::to_vec));
            for ring in &rings {
                for (a, b) in ring_segments(ring) {
                    segments.push(PourSegment {
                        envelope: rstar::AABB::from_corners(
                            [
                                a.x.get().min(b.x.get()) as f64 / 1e6,
                                a.y.get().min(b.y.get()) as f64 / 1e6,
                            ],
                            [
                                a.x.get().max(b.x.get()) as f64 / 1e6,
                                a.y.get().max(b.y.get()) as f64 / 1e6,
                            ],
                        ),
                        a,
                        b,
                        object: object_index as u32,
                    });
                }
            }
        }
        if segments.is_empty() {
            continue;
        }
        let tree = RTree::bulk_load(segments);

        for (index, object) in layer.objects.iter().enumerate() {
            if !matches!(
                object.kind,
                ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Flash
            ) {
                continue;
            }
            let ring = object_ring(layer, object);
            if ring.is_empty() {
                continue;
            }
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            let query = rstar::AABB::from_corners(
                [
                    bounds.min().x.get() as f64 / 1e6 - limit,
                    bounds.min().y.get() as f64 / 1e6 - limit,
                ],
                [
                    bounds.max().x.get() as f64 / 1e6 + limit,
                    bounds.max().y.get() as f64 / 1e6 + limit,
                ],
            );
            let reach = object.width.get() / 2;

            for segment in tree.locate_in_envelope_intersecting(query) {
                if segment.object as usize == index {
                    continue;
                }
                if let Some(nets) = nets {
                    let left = nets.get(&(layer_index, index));
                    let right = nets.get(&(layer_index, segment.object as usize));
                    if let (Some(left), Some(right)) = (left, right)
                        && left == right
                    {
                        continue;
                    }
                }
                let mut best = i64::MAX;
                for (c, d) in ring_segments(&ring) {
                    best = best.min(segment_distance(c, d, segment.a, segment.b));
                }
                if best == i64::MAX {
                    continue;
                }
                let gap = (best - reach).max(0);
                if gap >= limit_nm {
                    continue;
                }
                let position = layer
                    .object_points(object)
                    .first()
                    .copied()
                    .unwrap_or(Point::ORIGIN);
                findings.push(Finding {
                    rule: "copper.spacing".to_owned(),
                    severity: Severity::Error,
                    layer: layer.name.clone(),
                    measured_nm: gap,
                    limit_nm,
                    position_nm: [position.x.get(), position.y.get()],
                    message: "copper is closer to a pour than the profile allows".to_owned(),
                });
                break;
            }
        }

        // Pour against pour: one finding per pair of region objects.
        let mut reported = BTreeSet::new();
        for segment in tree.iter() {
            let query = rstar::AABB::from_corners(
                [
                    segment.a.x.get().min(segment.b.x.get()) as f64 / 1e6 - limit,
                    segment.a.y.get().min(segment.b.y.get()) as f64 / 1e6 - limit,
                ],
                [
                    segment.a.x.get().max(segment.b.x.get()) as f64 / 1e6 + limit,
                    segment.a.y.get().max(segment.b.y.get()) as f64 / 1e6 + limit,
                ],
            );
            for other in tree.locate_in_envelope_intersecting(query) {
                if other.object <= segment.object {
                    continue;
                }
                let pair = (segment.object, other.object);
                if reported.contains(&pair) {
                    continue;
                }
                if let Some(nets) = nets {
                    let left = nets.get(&(layer_index, segment.object as usize));
                    let right = nets.get(&(layer_index, other.object as usize));
                    if let (Some(left), Some(right)) = (left, right)
                        && left == right
                    {
                        continue;
                    }
                }
                let gap = segment_distance(segment.a, segment.b, other.a, other.b);
                if gap >= limit_nm {
                    continue;
                }
                reported.insert(pair);
                findings.push(Finding {
                    rule: "copper.spacing".to_owned(),
                    severity: Severity::Error,
                    layer: layer.name.clone(),
                    measured_nm: gap,
                    limit_nm,
                    position_nm: [
                        (segment.a.x.get() + segment.b.x.get()) / 2,
                        (segment.a.y.get() + segment.b.y.get()) / 2,
                    ],
                    message: "pours are closer than the profile allows".to_owned(),
                });
            }
        }
    }
}

/// Reports copper closer than the profile spacing allows.
///
/// Pads and traces are compared pairwise. Pours are handled separately: their
/// bounding boxes cover the layer, so a box query cannot narrow anything; the
/// next pass queries their boundary segments instead.
fn check_spacing(
    board: &Board,
    profile: &Profile,
    nets: Option<&NetMap>,
    findings: &mut Vec<Finding>,
) {
    use rstar::RTree;

    let limit_nm = profile.spacing_nm;
    if limit_nm <= 0 {
        return;
    }
    let limit = limit_nm as f64 / 1_000_000.0;

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind != LayerKind::Copper {
            continue;
        }

        let mut candidates = Vec::new();
        for (index, object) in layer.objects.iter().enumerate() {
            if !matches!(
                object.kind,
                ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Flash
            ) {
                continue;
            }
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            candidates.push(Candidate {
                envelope: rstar::AABB::from_corners(
                    [
                        bounds.min().x.get() as f64 / 1e6,
                        bounds.min().y.get() as f64 / 1e6,
                    ],
                    [
                        bounds.max().x.get() as f64 / 1e6,
                        bounds.max().y.get() as f64 / 1e6,
                    ],
                ),
                object: index as u32,
            });
        }
        if candidates.len() < 2 {
            continue;
        }
        let tree = RTree::bulk_load(candidates);

        for (index, object) in layer.objects.iter().enumerate() {
            if !matches!(
                object.kind,
                ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Flash
            ) {
                continue;
            }
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            let query = rstar::AABB::from_corners(
                [
                    bounds.min().x.get() as f64 / 1e6 - limit,
                    bounds.min().y.get() as f64 / 1e6 - limit,
                ],
                [
                    bounds.max().x.get() as f64 / 1e6 + limit,
                    bounds.max().y.get() as f64 / 1e6 + limit,
                ],
            );

            for other in tree.locate_in_envelope_intersecting(query) {
                if other.object as usize <= index {
                    continue;
                }
                if let Some(nets) = nets {
                    let left = nets.get(&(layer_index, index));
                    let right = nets.get(&(layer_index, other.object as usize));
                    if let (Some(left), Some(right)) = (left, right)
                        && left == right
                    {
                        continue;
                    }
                }
                let Some(neighbour) = layer.objects.get(other.object as usize) else {
                    continue;
                };
                let Some(neighbour_bounds) = layer.object_bounds_geometry(neighbour) else {
                    continue;
                };
                let box_gap = box_distance(bounds, neighbour_bounds);
                if box_gap >= limit_nm {
                    continue;
                }
                let Some(gap) = ring_distance(layer, object, neighbour) else {
                    continue;
                };
                if gap >= limit_nm {
                    continue;
                }
                let position = layer
                    .object_points(object)
                    .first()
                    .copied()
                    .unwrap_or(etcharion_model::Point::ORIGIN);
                findings.push(Finding {
                    rule: "copper.spacing".to_owned(),
                    severity: Severity::Error,
                    layer: layer.name.clone(),
                    measured_nm: gap,
                    limit_nm,
                    position_nm: [position.x.get(), position.y.get()],
                    message: "copper is closer to a neighbour than the profile allows".to_owned(),
                });
            }
        }
    }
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
                .any(|finding| finding.rule == "copper.to_edge"),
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
    fn a_tight_mask_opening_is_reported() {
        let report = run(&mask_and_copper(1_020_000), &profile());
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule == "mask.expansion")
            .expect("mask finding");
        assert_eq!(finding.measured_nm, 10_000);
    }

    #[test]
    fn a_generous_mask_opening_is_not_reported() {
        let report = run(&mask_and_copper(1_200_000), &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "mask.expansion")
        );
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
                .any(|finding| finding.rule == "silkscreen.width")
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
                .any(|finding| finding.rule == "silkscreen.over_pad"),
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
                .any(|finding| finding.rule == "silkscreen.over_pad")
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
                .any(|finding| finding.rule == "assembly.outside")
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
                .any(|finding| finding.rule == "drill.aspect_ratio")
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
                .any(|finding| finding.rule == "drill.aspect_ratio")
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
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.0, 1.0)], &[]);
        layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point(1.9, 1.0)], &[]);
        let mut board = Board::new();
        board.push(layer);
        let report = run(&board, &profile());
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule == "mask.web")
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
                .any(|finding| finding.rule == "drill.spacing")
        );
    }

    #[test]
    fn a_thin_annular_ring_is_reported() {
        let report = run(&pad_and_drill(800_000), &profile());
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule == "annular.ring")
            .expect("annular finding");
        assert_eq!(finding.measured_nm, 100_000);
        assert_eq!(finding.limit_nm, 130_000);
    }

    #[test]
    fn a_wide_annular_ring_is_not_reported() {
        let report = run(&pad_and_drill(500_000), &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "annular.ring")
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
            .find(|finding| finding.rule == "copper.spacing")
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
            .find(|finding| finding.rule == "copper.spacing")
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
                .any(|finding| finding.rule == "copper.spacing")
        );
    }

    #[test]
    fn two_pours_with_space_are_not_reported() {
        let report = run(&two_pours(0.2), &profile());
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.rule == "copper.spacing")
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
                .any(|finding| finding.rule == "copper.spacing")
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
