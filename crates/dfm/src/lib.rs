//! Design-for-manufacturing checks.
//!
//! A profile is data: a named set of fabrication limits. The engine applies it
//! to the canonical board and returns immutable findings with the measured
//! value, the limit and the position, sorted so two runs on the same board
//! produce the same report.
//!
//! This slice covers the rules that need no connectivity: trace width, copper to
//! edge, drill diameter and board size. Clearance between neighbours and
//! net-aware checks need pairs and nets, and land with the netlist.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use etcharion_model::{Board, LayerKind, Nm, ObjectKind, Point};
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

/// A finished report.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Report {
    /// Profile that produced it.
    pub profile: String,
    /// Findings, sorted by rule, layer and position.
    pub findings: Vec<Finding>,
}

impl Report {
    /// Counts findings of one severity.
    #[must_use]
    pub fn count(&self, severity: Severity) -> usize {
        self.findings
            .iter()
            .filter(|finding| finding.severity == severity)
            .count()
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

/// Runs every implemented rule.
#[must_use]
pub fn run(board: &Board, profile: &Profile) -> Report {
    let mut findings = Vec::new();
    check_board_size(board, profile, &mut findings);
    check_trace_width(board, profile, &mut findings);
    check_drills(board, profile, &mut findings);
    check_copper_to_edge(board, profile, &mut findings);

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

/// Approximates copper-to-edge with bounding boxes.
///
/// A real clearance needs ring-to-ring distance, which arrives with the
/// clearance rule; a box test is deliberately conservative and cheap.
fn check_copper_to_edge(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let Some(outline) = board
        .layers
        .iter()
        .find(|layer| layer.kind == LayerKind::Outline)
        .and_then(|layer| layer.bounds())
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
}
