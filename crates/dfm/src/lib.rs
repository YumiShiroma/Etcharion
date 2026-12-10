//! Design-for-manufacturing checks.
//!
//! A profile is data: a named set of fabrication limits. The engine applies it
//! to the canonical board and returns immutable findings with the measured
//! value, the limit and the position, sorted so two runs on the same board
//! produce the same report.
//!
//! Connectivity is passed in as a net map, not imported here. The grouping and
//! the drill landing rule come from the netlist crate, so a pair the extractor
//! calls one conductor cannot be a short in DFM. A caller with an imported net
//! map makes clearance net-aware without writing a second extractor.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::collections::{BTreeMap, BTreeSet};

use etcharion_model::{
    BBox, Board, GraphicObject, Layer, LayerKind, LayerSide, NetSource, Nm, ObjectKind, Point,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

mod connectivity;
pub mod d356;
mod ipc;
pub mod panel;
mod profile;
mod report;
mod rules;
mod shape;
pub mod store;
mod template;

#[cfg(test)]
mod tests;

use connectivity::{Connectivity, NetState};
pub use d356::{NetlistReport, apply_netlist};
pub use profile::{ConductorCondition, NotChecked, Profile, ValueSource};
use rules::*;
use shape::{ShapeItem, index_layer, shape_distance};
pub use template::{BoardType, FoilValues, Level, Template, TemplateRow};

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
    /// Layer the finding belongs to, empty for board-level and component rules.
    pub layer: String,
    /// Index of [the layer](Self::layer) in the board the report was run on.
    ///
    /// The name is for the report table; the UI resolves visibility and the
    /// objects to mark by this index, so a case difference or a renamed layer
    /// cannot make a finding look hidden. Absent for a finding about
    /// components or the board as a whole, and for a report written before the
    /// index was carried.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer_index: Option<usize>,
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
    /// The individual places this finding stands for, worst first.
    #[serde(default)]
    pub sites: Vec<Site>,
}

/// One place a finding points at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Site {
    /// Where to look, in nanometres.
    pub position_nm: [i64; 2],
    /// What was measured there, in nanometres.
    pub measured_nm: i64,
    /// First point of the measured pair, when the rule compares two objects.
    #[serde(default)]
    pub a_nm: Option<[i64; 2]>,
    /// Second point of the pair.
    #[serde(default)]
    pub b_nm: Option<[i64; 2]>,
}

/// A reviewed finding that is accepted without changing its measurement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waiver {
    /// Rule identifier.
    pub rule: String,
    /// Layer, when the waiver is layer-specific.
    #[serde(default)]
    pub layer: Option<String>,
    /// Position in millimetres, when the waiver is position-specific. Absent
    /// for a rule-wide waiver, which accepts every finding of the rule (and the
    /// layer, when one is named).
    #[serde(default)]
    pub position_mm: Option<[f64; 2]>,
    /// Profile the waiver was accepted under. Absent in files written before
    /// profiles were matched; such a waiver keeps applying to every profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Why it is accepted.
    #[serde(default)]
    pub reason: Option<String>,
    /// When it was accepted, in seconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<u64>,
    /// How many instances the rule carried when the waiver was made, so a bulk
    /// entry still says what it silenced after a later run finds none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count_at_time: Option<usize>,
}

impl Waiver {
    /// Whether this waiver accepts `finding` in `profile`.
    ///
    /// The rule always has to match. A layer, when named, has to match too, and
    /// a profile, when the waiver carries one, has to be the report's profile:
    /// a decision made under one set of limits never silences another. A
    /// position, when present, narrows the match to one finding; without one the
    /// waiver covers the whole rule (or rule and layer).
    #[must_use]
    pub fn accepts(&self, finding: &Finding, profile: &str) -> bool {
        if self.rule != finding.rule {
            return false;
        }
        if let Some(profile_id) = &self.profile
            && profile_id != profile
        {
            return false;
        }
        if let Some(layer) = &self.layer
            && layer != &finding.layer
        {
            return false;
        }
        if let Some([x, y]) = self.position_mm {
            let dx = (Nm::new(finding.position_nm[0]).to_mm() - x).abs();
            let dy = (Nm::new(finding.position_nm[1]).to_mm() - y).abs();
            if dx > 0.01 || dy > 0.01 {
                return false;
            }
        }
        true
    }

    /// Checks the position a constructor cannot: it must be finite and fit the
    /// nanometre range the finding positions use.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::Invalid`] naming the coordinate and its value.
    pub fn validate(&self) -> Result<(), DfmError> {
        let Some([x, y]) = self.position_mm else {
            return Ok(());
        };
        for (key, value) in [("position_mm[0]", x), ("position_mm[1]", y)] {
            if !value.is_finite() {
                return Err(DfmError::Invalid {
                    key,
                    value: format!("{value}"),
                    reason: "a position must be a finite number",
                });
            }
            if !Nm::mm_fits(value) {
                return Err(DfmError::Invalid {
                    key,
                    value: format!("{value}"),
                    reason: "the coordinate is outside the nanometre range",
                });
            }
        }
        Ok(())
    }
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

/// The profile sizes, for the report header.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SpacingSummary {
    /// The profile-level copper-to-copper spacing, in nanometres.
    pub profile_nm: i64,
    /// The strictest IPC-2221B spacing the board's layers can need, in nm.
    pub ipc_nm: i64,
    /// The column that strictest value came from.
    pub condition: ConductorCondition,
    /// Highest peak voltage the value was read for.
    pub voltage_v: f64,
}

/// A finished report.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Report {
    /// Profile that produced it.
    pub profile: String,
    /// IPC performance class the profile was made for.
    #[serde(default = "default_ipc_class")]
    pub ipc_class: u8,
    /// Template name the profile was created from, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// Service level identifier, such as `advanced`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    /// Copper foil thickness that was selected, in micrometres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foil_um: Option<u16>,
    /// The spacing the voltage band required, absent when no voltage is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<SpacingSummary>,
    /// Distinct nets the run was given; zero when it had no connectivity.
    #[serde(default)]
    pub nets: usize,
    /// Where those nets came from, absent when the run had no connectivity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net_source: Option<NetSource>,
    /// What an IPC-D-356 netlist import did, absent when no netlist was read.
    ///
    /// Boxed so the report stays small enough for the UI's job result enum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub netlist: Option<Box<NetlistReport>>,
    /// Findings, sorted by rule, layer and position.
    pub findings: Vec<Finding>,
    /// Findings accepted by a waiver.
    #[serde(default)]
    pub waived: Vec<WaivedFinding>,
}

fn default_ipc_class() -> u8 {
    2
}

/// A DFM failure.
#[derive(Debug, Error)]
pub enum DfmError {
    /// The profile could not be read or parsed.
    #[error("cannot read the profile: {0}")]
    Profile(String),
    /// The template could not be read, parsed or validated.
    #[error("cannot read the template: {0}")]
    Template(String),
    /// A limit or waiver value is outside the range its rule can use.
    #[error("`{key}` is {value}: {reason}")]
    Invalid {
        /// The field or key involved.
        key: &'static str,
        /// The value as the document spelled it.
        value: String,
        /// Why it cannot be used.
        reason: &'static str,
    },
}

/// Object to net id, keyed by layer and object index.
pub type NetMap = BTreeMap<(usize, usize), u32>;

/// Connectivity handed to the rules, with where it came from.
///
/// A short is only provable from a net a file stated. Numbers the extractor
/// assigned by geometry describe junctions it happened to see, not the nets the
/// artwork carries, so the engine refuses to call them a short.
#[derive(Clone, Copy, Debug)]
pub struct Nets<'a> {
    /// Object to net id, keyed by layer and object index.
    pub map: &'a NetMap,
    /// Provenance of those ids.
    pub source: NetSource,
}

impl<'a> Nets<'a> {
    /// Connectivity the extractor derived from artwork.
    #[must_use]
    pub fn extracted(map: &'a NetMap) -> Self {
        Self {
            map,
            source: NetSource::Extracted,
        }
    }

    /// Connectivity a file supplied, with the names it stated.
    #[must_use]
    pub fn imported(map: &'a NetMap) -> Self {
        Self {
            map,
            source: NetSource::Imported,
        }
    }
}

/// The nets an artwork states on its own objects.
///
/// A reader that carries a file's net names writes the name into the object's
/// `.N` attribute, which is where the canonical model keeps the net a `Set net`
/// or an ODB++ feature belongs to. This turns those names into the map the
/// rules take, with one id per distinct name, so the report can say the names
/// are imported instead of extracted.
#[derive(Clone, Debug)]
pub struct ImportedNets {
    map: NetMap,
    objects: usize,
}

impl ImportedNets {
    /// The connectivity, marked as imported.
    #[must_use]
    pub fn nets(&self) -> Nets<'_> {
        Nets {
            map: &self.map,
            source: NetSource::Imported,
        }
    }

    /// Distinct net names.
    #[must_use]
    pub fn len(&self) -> usize {
        self.map.values().copied().collect::<BTreeSet<_>>().len()
    }

    /// Whether the artwork named no object.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Objects the artwork put in a named net.
    #[must_use]
    pub fn objects(&self) -> usize {
        self.objects
    }
}

/// The nets the board's objects state, when any carry an `.N` name.
///
/// `None` means the file named nothing, so the caller has to fall back to the
/// extractor. A name on mask or silk copper is ignored: only a copper layer
/// decides connectivity.
#[must_use]
pub fn imported_nets(board: &Board) -> Option<ImportedNets> {
    let mut names = BTreeSet::new();
    for layer in board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Copper)
    {
        for object in &layer.objects {
            if let Some(name) = net_name(layer, object) {
                names.insert(name.to_owned());
            }
        }
    }
    if names.is_empty() {
        return None;
    }
    let ids: BTreeMap<String, u32> = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| (name, index as u32))
        .collect();
    let mut map = NetMap::new();
    let mut objects = 0;
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        for (object_index, object) in layer.objects.iter().enumerate() {
            if let Some(name) = net_name(layer, object)
                && let Some(id) = ids.get(name)
            {
                map.insert((layer_index, object_index), *id);
                objects += 1;
            }
        }
    }
    Some(ImportedNets { map, objects })
}

/// An object's `.N` net name, when it carries a non-empty one.
fn net_name<'a>(layer: &'a etcharion_model::Layer, object: &GraphicObject) -> Option<&'a str> {
    layer
        .object_attributes(object)
        .and_then(|attributes| attributes.get(".N"))
        .map(String::as_str)
        .filter(|name| !name.is_empty())
}

/// Runs every implemented rule without connectivity.
#[must_use]
pub fn run(board: &Board, profile: &Profile) -> Report {
    run_with_nets(board, profile, None)
}

/// Runs every implemented rule, optionally skipping same-net clearance pairs.
#[must_use]
pub fn run_with_nets(board: &Board, profile: &Profile, nets: Option<Nets<'_>>) -> Report {
    run_with_netlist(board, profile, nets, None)
}

/// Runs every rule with connectivity and, optionally, an imported test netlist.
///
/// The import itself is [`apply_netlist`]: it writes the names into the pads it
/// matched. This entry point only carries what the import measured into the
/// report, so the header can say `Nets: N imported (netlist)` and a name the
/// artwork and the file disagree on becomes one data finding.
#[must_use]
pub fn run_with_netlist(
    board: &Board,
    profile: &Profile,
    nets: Option<Nets<'_>>,
    netlist: Option<&NetlistReport>,
) -> Report {
    let profile = &profile.resolve(board);
    let connectivity = nets.map(|nets| Connectivity::new(board, nets.map));
    let mut findings = Vec::new();
    check_board_size(board, profile, &mut findings);
    check_stackup_dielectric(board, profile, &mut findings);
    check_outline(board, &mut findings);
    check_trace_width(board, profile, &mut findings);
    check_drills(board, profile, &mut findings);
    check_via_diameter(board, profile, &mut findings);
    check_microvia_aspect(board, profile, &mut findings);
    check_microvia_land(board, profile, &mut findings);
    check_pth_clearance(board, profile, connectivity.as_ref(), &mut findings);
    check_npth_clearance(board, profile, connectivity.as_ref(), &mut findings);
    check_aspect(board, profile, &mut findings);
    check_annular(board, profile, &mut findings);
    check_mask_expansion(board, profile, &mut findings);
    check_silkscreen_width(board, profile, &mut findings);
    check_silkscreen_over_pad(board, profile, &mut findings);
    check_mask_web(board, profile, connectivity.as_ref(), &mut findings);
    check_mask_trace_clearance(board, profile, connectivity.as_ref(), &mut findings);
    check_paste_wall(board, profile, &mut findings);
    check_paste_area_ratio(board, profile, &mut findings);
    check_hole_spacing(board, profile, &mut findings);
    check_assembly(board, &mut findings);
    check_copper_to_edge(board, profile, &mut findings);
    check_spacing(
        board,
        profile,
        nets.map(|nets| nets.map),
        connectivity.as_ref(),
        &mut findings,
    );
    check_region_spacing(
        board,
        profile,
        nets.map(|nets| nets.map),
        connectivity.as_ref(),
        &mut findings,
    );
    if let Some(connectivity) = connectivity.as_ref() {
        let source = nets.map_or(NetSource::Extracted, |nets| nets.source);
        check_copper_shorts(board, connectivity, source, &mut findings);
    }
    if let Some(netlist) = netlist
        && netlist.conflicts > 0
    {
        let mut message = format!(
            "{} pad{} named differently by the netlist and the artwork; the artwork keeps its name",
            netlist.conflicts,
            if netlist.conflicts == 1 { "" } else { "s" }
        );
        if !netlist.conflict_samples.is_empty() {
            message.push_str(&format!(": {}", netlist.conflict_samples.join("; ")));
        }
        findings.push(Finding {
            rule: "netlist.conflict".to_owned(),
            severity: Severity::Warning,
            count: netlist.conflicts,
            layer: String::new(),
            layer_index: None,
            measured_nm: 0,
            limit_nm: 0,
            position_nm: [0, 0],
            message,
            sites: Vec::new(),
        });
    }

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

    // The template is a file the user installed, so the engine no longer has a
    // name to resolve it to: the identifier the profile recorded is the origin.
    let origin = profile.template_origin();
    let (net_count, net_source) = nets.map_or((0, None), |nets| {
        let distinct = nets.map.values().copied().collect::<BTreeSet<_>>().len();
        (distinct, Some(nets.source))
    });
    let spacing = spacing_summary(board, profile);
    Report {
        profile: profile.id.clone(),
        ipc_class: profile.ipc_class,
        template: origin.as_ref().map(|(name, _, _)| name.clone()),
        level: origin.as_ref().map(|(_, level, _)| level.clone()),
        foil_um: origin.as_ref().and_then(|(_, _, foil)| *foil),
        spacing,
        nets: net_count,
        net_source,
        netlist: netlist.map(|note| Box::new(note.clone())),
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
    "mask.web",
    "silkscreen.min_width",
    "silkscreen.pad_clearance",
    "mask.copper",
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
        // The first duplicate brings the kept finding's own place with it; the
        // rest are appended so the checklist can walk every spot.
        let incoming: Vec<Site> = if finding.sites.is_empty() {
            vec![Site {
                position_nm: finding.position_nm,
                measured_nm: finding.measured_nm,
                a_nm: None,
                b_nm: None,
            }]
        } else {
            finding.sites.clone()
        };
        let kept = &mut result[position];
        if kept.sites.is_empty() {
            kept.sites.push(Site {
                position_nm: kept.position_nm,
                measured_nm: kept.measured_nm,
                a_nm: None,
                b_nm: None,
            });
        }
        kept.sites.extend(incoming);
        kept.count += finding.count;
        if finding.measured_nm < kept.measured_nm {
            kept.measured_nm = finding.measured_nm;
            kept.limit_nm = finding.limit_nm;
            kept.position_nm = finding.position_nm;
            // The worst measurement may be the one the voltage column set, so
            // the message that names the column has to travel with it.
            kept.message = finding.message;
        }
        if finding.severity > kept.severity {
            kept.severity = finding.severity;
        }
    }
    // Worst first: the walk starts where the problem is.
    for finding in &mut result {
        finding.sites.sort_by_key(|site| site.measured_nm);
    }
    result
}

/// Every copper layer, with its index in the board.
///
/// One place decides what counts as copper, so a rule that grows a new notion
/// of it changes this function rather than every loop that walks the layers.
fn copper_layers(board: &Board) -> impl Iterator<Item = (usize, &Layer)> + '_ {
    board
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == LayerKind::Copper)
}

/// Whether a solder-mask layer exists on this side, openings or not.
fn side_has_mask_layer(board: &Board, side: LayerSide) -> bool {
    board
        .layers
        .iter()
        .any(|layer| layer.kind() == LayerKind::SolderMask && layer.side == side)
}

/// Whether a solder-mask layer on this side carries an opening.
fn side_has_mask_opening(board: &Board, side: LayerSide) -> bool {
    board.layers.iter().any(|layer| {
        layer.kind() == LayerKind::SolderMask
            && layer.side == side
            && layer.objects.iter().any(|object| !object.clear)
    })
}

/// The strictest spacing the profile's voltage can require on this board.
///
/// The header may only claim the IPC column governs when it can: inner copper
/// is `B1`, an outer layer with any mask opening can reach `B2`, and an outer
/// layer fully covered by mask is `B4`. Taking the widest of those is the same
/// conservative choice the per-pair rule makes.
fn spacing_summary(board: &Board, profile: &Profile) -> Option<SpacingSummary> {
    if profile.voltage_v <= 0.0 {
        return None;
    }
    let mut worst: Option<(ConductorCondition, i64)> = None;
    for layer in &board.layers {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        let condition = if layer.side == LayerSide::Inner {
            ConductorCondition::B1
        } else if profile.conductor_condition == ConductorCondition::B2
            || !side_has_mask_layer(board, layer.side)
            || side_has_mask_opening(board, layer.side)
        {
            ConductorCondition::B2
        } else {
            ConductorCondition::B4
        };
        let limit_nm = ipc::spacing_limit_nm(profile.voltage_v, condition);
        if worst.is_none_or(|(_, current)| limit_nm > current) {
            worst = Some((condition, limit_nm));
        }
    }
    let (condition, ipc_nm) = worst?;
    Some(SpacingSummary {
        profile_nm: profile.spacing_nm,
        ipc_nm,
        condition,
        voltage_v: profile.voltage_v,
    })
}

fn pad_radius(shape: &etcharion_model::ApertureShape) -> Option<i64> {
    use etcharion_model::ApertureShape;
    match shape {
        ApertureShape::Circle { diameter } => Some(diameter.get() / 2),
        ApertureShape::Rectangle { width, height, .. }
        | ApertureShape::Obround { width, height, .. }
        | ApertureShape::RoundedRectangle { width, height, .. } => {
            Some(width.get().min(height.get()) / 2)
        }
        ApertureShape::Polygon { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => None,
    }
}

/// One object in a box tree, by index inside its layer.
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

/// Allowance when a measurement is compared with a minimum, in nanometres.
///
/// A Gerber coordinate keeps four decimals, a 100 nm grid, and a clearance is
/// the difference of two rounded points, so a conductor drawn exactly to the
/// limit can measure a fraction of a micrometre short. One micrometre is ten
/// times that grid and still below the smallest step a fabricator controls
/// (tens of micrometres). On the job this was measured on, the rounding cluster
/// ended at 879 nm short and the next gap was 2 258 nm short: one micrometre
/// absorbs the first without turning the second into a pass, so it is not a
/// licence to ignore a real error.
pub(crate) const CLEARANCE_TOLERANCE_NM: i64 = 1_000;

/// Whether a measurement is below a minimum by more than the rounding allowance.
///
/// At the limit and within [`CLEARANCE_TOLERANCE_NM`] of it count as meeting
/// the limit; only a value still short after the allowance is a violation.
pub(crate) fn below_minimum(measured_nm: i64, limit_nm: i64) -> bool {
    measured_nm < limit_nm.saturating_sub(CLEARANCE_TOLERANCE_NM)
}

fn mm(nm: i64) -> String {
    format!("{:.4}", Nm::new(nm).to_mm())
}

/// Convenience wrapper used by tests and the CLI.
#[must_use]
pub fn point(x_mm: f64, y_mm: f64) -> Point {
    Point::new(
        Nm::new((x_mm * 1_000_000.0) as i64),
        Nm::new((y_mm * 1_000_000.0) as i64),
    )
}

/// The edges of a closed ring, including the one back to its first point.
///
/// A ring is closed by its definition: the edge from its last point to its
/// first belongs to it as much as the others. This is the one place the
/// closure is spelled, so every walk agrees on where the ring ends.
fn ring_edges(ring: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    let len = if ring.len() < 2 { 0 } else { ring.len() };
    (0..len).map(move |index| (ring[index], ring[(index + 1) % len]))
}

fn ring_segments(ring: &[Point]) -> Vec<(Point, Point)> {
    ring_edges(ring).collect()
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

fn object_ring(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) -> Vec<etcharion_model::Point> {
    layer
        .object_rings(object)
        .into_iter()
        .next()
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
    let left_segments = closed_segments(&left_points, left.kind);
    let right_segments = closed_segments(&right_points, right.kind);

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

/// The edges of a closed ring, including the one back to its first point.
///
/// A flash or a region is a polygon, and the edge from its last point to its
/// first is copper like the rest. Dropping it made a rotated pad's corner edge
/// invisible and turned a trace landing on it into a phantom gap.
fn closed_segments(
    points: &[etcharion_model::Point],
    kind: ObjectKind,
) -> Vec<(etcharion_model::Point, etcharion_model::Point)> {
    let mut edges = segments(points);
    if matches!(kind, ObjectKind::Flash | ObjectKind::Region) && points.len() > 2 {
        edges.push((points[points.len() - 1], points[0]));
    }
    edges
}

fn segment_distance(
    a: etcharion_model::Point,
    b: etcharion_model::Point,
    c: etcharion_model::Point,
    d: etcharion_model::Point,
) -> i64 {
    segment_closest(a, b, c, d).0
}

/// Distance between two segments and the pair of points that achieve it.
fn segment_closest(
    a: etcharion_model::Point,
    b: etcharion_model::Point,
    c: etcharion_model::Point,
    d: etcharion_model::Point,
) -> (i64, etcharion_model::Point, etcharion_model::Point) {
    let mut best = (i64::MAX, a, c);
    for (point, start, end) in [(c, a, b), (d, a, b), (a, c, d), (b, c, d)] {
        let (distance, on) = point_segment_closest(point, start, end);
        if distance < best.0 {
            best = (distance, point, on);
        }
    }
    if segments_intersect(a, b, c, d) {
        return (0, best.1, best.1);
    }
    best
}

/// The point on `start..end` closest to `point`, and the distance between them.
fn point_segment_closest(
    point: etcharion_model::Point,
    start: etcharion_model::Point,
    end: etcharion_model::Point,
) -> (i64, etcharion_model::Point) {
    let px = point.x.get() as f64;
    let py = point.y.get() as f64;
    let ax = start.x.get() as f64;
    let ay = start.y.get() as f64;
    let dx = (end.x.get() - start.x.get()) as f64;
    let dy = (end.y.get() - start.y.get()) as f64;
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared <= f64::EPSILON {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / length_squared).clamp(0.0, 1.0)
    };
    let cx = ax + t * dx;
    let cy = ay + t * dy;
    (
        (px - cx).hypot(py - cy) as i64,
        etcharion_model::Point::new(Nm::new(cx.round() as i64), Nm::new(cy.round() as i64)),
    )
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
