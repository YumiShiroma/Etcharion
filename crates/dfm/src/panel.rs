//! Handling checks on a panelized array.
//!
//! These rules look at the array as the fabricator handles it, not at the
//! artwork: how much material stands between an image and the panel edge, how
//! wide a rail is, how big a mouse bite must be drilled. The geometry they need
//! is plain data — the panel outline, the cell each image occupies, and the few
//! numbers the specification carries — so this module does not know the panel
//! builder, and the builder does not know the limits.
//!
//! Rule identifiers match the reference engine's, so a report from either side
//! can be compared rule by rule.

use etcharion_model::{BBox, Nm, Point};
use serde::{Deserialize, Serialize};

use crate::{Finding, Report, Severity};

/// Handling limits for an array, in millimetres or counts.
///
/// The defaults are the reference engine's; a profile may narrow them, and a
/// fabricator that publishes its own numbers should override them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    /// Material between an image and the panel edge.
    pub edge_clearance_mm: f64,
    /// Narrowest rail the fabricator will handle.
    pub rail_width_mm: f64,
    /// Gap between neighbouring images.
    pub board_to_board_mm: f64,
    /// Narrowest tab that survives depanelization.
    pub tab_width_mm: f64,
    /// Fiducials the assembly machine needs.
    pub fiducial_count: f64,
    /// Narrowest V-score the fabricator will cut.
    pub vscore_width_mm: f64,
    /// Smallest mouse-bite drill.
    pub mouse_bite_min_mm: f64,
    /// Largest mouse-bite drill.
    pub mouse_bite_max_mm: f64,
    /// Whether a panel without rails is a finding, not a choice.
    pub require_rails: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            edge_clearance_mm: 0.5,
            rail_width_mm: 2.0,
            board_to_board_mm: 1.0,
            tab_width_mm: 2.0,
            fiducial_count: 3.0,
            vscore_width_mm: 0.2,
            mouse_bite_min_mm: 0.2,
            mouse_bite_max_mm: 1.0,
            require_rails: true,
        }
    }
}

/// The array as the checks see it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// The panel outline.
    pub panel: Option<BBox>,
    /// One box per image, in panel coordinates.
    pub cells: Vec<BBox>,
    /// Rail width; zero when there is no rail.
    pub rail_mm: f64,
    /// Whether the specification asks for rails at all.
    pub rails: bool,
    /// Tab width; zero when the array is held by V-score only.
    pub tab_mm: f64,
    /// Whether the array is milled and bridged rather than scored.
    pub tabs: bool,
    /// V-score seam width; zero when no seam is cut.
    pub vscore_mm: f64,
    /// Mouse-bite drill diameter; zero when there are no perforations.
    pub mouse_bite_mm: f64,
    /// Whether the array asks for fiducials at all: an array without rails has
    /// nowhere to put one, and a check for a mark nobody asked for is noise.
    pub fiducials_enabled: bool,
    /// Fiducial centres.
    pub fiducials: Vec<Point>,
    /// Images deliberately marked bad.
    pub bad: usize,
}

/// Runs every handling rule over the array.
///
/// The findings come out in the engine's order — rule by rule, each rule at most
/// one row — so two runs and two implementations can be compared without
/// sorting first.
#[must_use]
pub fn check(layout: &Layout, limits: &Limits) -> Report {
    let mut findings = Vec::new();
    edge_clearance(layout, limits, &mut findings);
    rails(layout, limits, &mut findings);
    board_to_board(layout, limits, &mut findings);
    tab_width(layout, limits, &mut findings);
    fiducials(layout, limits, &mut findings);
    vscore(layout, limits, &mut findings);
    bad_images(layout, &mut findings);
    mouse_bite(layout, limits, &mut findings);
    findings.sort_by(|left, right| {
        left.rule
            .cmp(&right.rule)
            .then(left.position_nm[0].cmp(&right.position_nm[0]))
            .then(left.position_nm[1].cmp(&right.position_nm[1]))
    });
    Report {
        profile: "panel".to_owned(),
        ipc_class: crate::default_ipc_class(),
        template: None,
        level: None,
        foil_um: None,
        spacing: None,
        nets: 0,
        net_source: None,
        netlist: None,
        findings,
        waived: Vec::new(),
    }
}

/// Millimetres as nanometres, for a limit that becomes a comparison.
fn nm(value: f64) -> i64 {
    (value * 1e6).round() as i64
}

/// One row per rule: a panel problem is one problem, however many places show
/// it, which is the same shape the board rules use.
fn add(
    findings: &mut Vec<Finding>,
    rule: &str,
    severity: Severity,
    measured_mm: f64,
    limit_mm: f64,
    position: Point,
    message: &str,
) {
    findings.push(Finding {
        rule: rule.to_owned(),
        severity,
        layer: String::new(),
        layer_index: None,
        count: 1,
        measured_nm: nm(measured_mm),
        limit_nm: nm(limit_mm),
        position_nm: [position.x.get(), position.y.get()],
        message: message.to_owned(),
        sites: Vec::new(),
    });
}

/// How much material stands between an image and the nearest panel edge.
fn edge_gap(panel: &BBox, cell: &BBox) -> i64 {
    let left = cell.min().x - panel.min().x;
    let right = panel.max().x - cell.max().x;
    let bottom = cell.min().y - panel.min().y;
    let top = panel.max().y - cell.max().y;
    left.min(right).min(bottom).min(top).get()
}

fn edge_clearance(layout: &Layout, limits: &Limits, findings: &mut Vec<Finding>) {
    let Some(panel) = &layout.panel else {
        return;
    };
    let limit = nm(limits.edge_clearance_mm);
    let mut worst: Option<(i64, Point)> = None;
    for cell in &layout.cells {
        let gap = edge_gap(panel, cell);
        if gap < limit && worst.is_none_or(|(seen, _)| gap < seen) {
            worst = Some((gap, cell.min()));
        }
    }
    if let Some((gap, position)) = worst {
        add(
            findings,
            "panel.edge_clearance",
            Severity::Error,
            Nm::new(gap).to_mm(),
            limits.edge_clearance_mm,
            position,
            "Board image is too close to the panel edge",
        );
    }
}

fn rails(layout: &Layout, limits: &Limits, findings: &mut Vec<Finding>) {
    if !limits.require_rails {
        return;
    }
    let width = if layout.rails { layout.rail_mm } else { 0.0 };
    if width < limits.rail_width_mm {
        add(
            findings,
            "panel.rail_clearance",
            Severity::Error,
            width,
            limits.rail_width_mm,
            Point::ORIGIN,
            "Panel rail is narrower than the handling minimum",
        );
    }
}

/// The narrowest material between two neighbouring images.
fn board_to_board(layout: &Layout, limits: &Limits, findings: &mut Vec<Finding>) {
    if layout.cells.len() < 2 {
        return;
    }
    let mut narrowest = i64::MAX;
    for (index, cell) in layout.cells.iter().enumerate() {
        for other in &layout.cells[index + 1..] {
            // Touching in either axis means they are neighbours in a row or a
            // column; diagonal pairs are not handled together.
            let across_x = (other.min().x - cell.max().x).max(cell.min().x - other.max().x);
            let across_y = (other.min().y - cell.max().y).max(cell.min().y - other.max().y);
            let gap = match (across_x.get() >= 0, across_y.get() >= 0) {
                (true, false) => across_x.get(),
                (false, true) => across_y.get(),
                _ => continue,
            };
            narrowest = narrowest.min(gap);
        }
    }
    if narrowest != i64::MAX && narrowest < nm(limits.board_to_board_mm) {
        add(
            findings,
            "panel.board_to_board",
            Severity::Error,
            Nm::new(narrowest).to_mm(),
            limits.board_to_board_mm,
            Point::ORIGIN,
            "Board-to-board gap is smaller than the routing minimum",
        );
    }
}

fn tab_width(layout: &Layout, limits: &Limits, findings: &mut Vec<Finding>) {
    if !layout.tabs || layout.tab_mm >= limits.tab_width_mm {
        return;
    }
    add(
        findings,
        "panel.tab_width",
        Severity::Error,
        layout.tab_mm,
        limits.tab_width_mm,
        Point::ORIGIN,
        "Panel tab is narrower than the handling minimum",
    );
}

fn fiducials(layout: &Layout, limits: &Limits, findings: &mut Vec<Finding>) {
    if !layout.fiducials_enabled {
        return;
    }
    let count = layout.fiducials.len() as f64;
    if count >= limits.fiducial_count {
        return;
    }
    add(
        findings,
        "panel.fiducial_count",
        Severity::Error,
        count,
        limits.fiducial_count,
        layout.fiducials.first().copied().unwrap_or(Point::ORIGIN),
        "Panel has fewer fiducials than the assembly minimum",
    );
}

fn vscore(layout: &Layout, limits: &Limits, findings: &mut Vec<Finding>) {
    if layout.vscore_mm <= 0.0 || layout.vscore_mm >= limits.vscore_width_mm {
        return;
    }
    add(
        findings,
        "panel.vscore",
        Severity::Error,
        layout.vscore_mm,
        limits.vscore_width_mm,
        Point::ORIGIN,
        "V-score seam is narrower than the fabrication minimum",
    );
}

fn bad_images(layout: &Layout, findings: &mut Vec<Finding>) {
    if layout.bad == 0 {
        return;
    }
    let count = layout.bad as f64;
    add(
        findings,
        "panel.bad_board",
        Severity::Info,
        count,
        0.0,
        Point::ORIGIN,
        &format!("{} image(s) are marked bad", layout.bad),
    );
}

fn mouse_bite(layout: &Layout, limits: &Limits, findings: &mut Vec<Finding>) {
    let diameter = layout.mouse_bite_mm;
    if diameter <= 0.0 {
        return;
    }
    if diameter < limits.mouse_bite_min_mm {
        add(
            findings,
            "panel.mouse_bite",
            Severity::Error,
            diameter,
            limits.mouse_bite_min_mm,
            Point::ORIGIN,
            "Mouse-bite drill is smaller than the fabrication minimum",
        );
    }
    if diameter > limits.mouse_bite_max_mm {
        add(
            findings,
            "panel.mouse_bite",
            Severity::Error,
            diameter,
            limits.mouse_bite_max_mm,
            Point::ORIGIN,
            "Mouse-bite drill is larger than the fabrication maximum",
        );
    }
}

/// The panel outline as a box, for a caller that has the width and height.
#[must_use]
pub fn outline(width_nm: i64, height_nm: i64) -> Option<BBox> {
    BBox::new(
        Point::new(Nm::ZERO, Nm::ZERO),
        Point::new(Nm::new(width_nm), Nm::new(height_nm)),
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2 × 2 array of 40 × 30 boards with a 3 mm gap and a 5 mm rail.
    fn array() -> Layout {
        let cell = |x: i64, y: i64| {
            BBox::new(
                Point::new(Nm::new(x * 1_000_000), Nm::new(y * 1_000_000)),
                Point::new(
                    Nm::new(x * 1_000_000 + 40_000_000),
                    Nm::new(y * 1_000_000 + 30_000_000),
                ),
            )
            .expect("a cell is a box")
        };
        Layout {
            panel: outline(91_000_000, 71_000_000),
            cells: vec![cell(5, 5), cell(48, 5), cell(5, 38), cell(48, 38)],
            rail_mm: 5.0,
            rails: true,
            tab_mm: 3.0,
            tabs: true,
            vscore_mm: 0.2,
            mouse_bite_mm: 0.5,
            fiducials_enabled: true,
            fiducials: vec![
                Point::new(Nm::new(2_500_000), Nm::new(2_500_000)),
                Point::new(Nm::new(88_500_000), Nm::new(2_500_000)),
                Point::new(Nm::new(2_500_000), Nm::new(68_500_000)),
            ],
            bad: 0,
        }
    }

    fn rules(report: &Report) -> Vec<&str> {
        report
            .findings
            .iter()
            .map(|finding| finding.rule.as_str())
            .collect()
    }

    #[test]
    fn a_handling_array_passes_every_rule() {
        let report = check(&array(), &Limits::default());
        assert!(report.findings.is_empty(), "{:?}", rules(&report));
    }

    #[test]
    fn an_image_that_leans_on_the_edge_is_reported_with_its_gap() {
        let mut layout = array();
        layout.cells[0] = BBox::new(
            Point::new(Nm::new(200_000), Nm::new(5_000_000)),
            Point::new(Nm::new(40_200_000), Nm::new(35_000_000)),
        )
        .expect("a cell is a box");
        let report = check(&layout, &Limits::default());
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule == "panel.edge_clearance")
            .expect("the 0.2 mm gap breaks the 0.5 mm limit");
        assert_eq!(finding.severity, Severity::Error);
        assert_eq!(finding.measured_nm, 200_000);
        assert_eq!(finding.limit_nm, 500_000);
    }

    #[test]
    fn the_specification_number_rules_speak_when_the_number_is_short() {
        let mut layout = array();
        layout.rail_mm = 1.0;
        layout.tab_mm = 1.5;
        layout.vscore_mm = 0.1;
        layout.mouse_bite_mm = 0.1;
        let report = check(&layout, &Limits::default());
        for rule in [
            "panel.rail_clearance",
            "panel.tab_width",
            "panel.vscore",
            "panel.mouse_bite",
        ] {
            assert!(rules(&report).contains(&rule), "{rule} did not fire");
        }
        // The same array with no rails is still a rail finding, not a silence.
        layout.rails = false;
        let report = check(&layout, &Limits::default());
        assert!(rules(&report).contains(&"panel.rail_clearance"));
    }

    #[test]
    fn a_narrow_gap_between_images_is_reported_once() {
        let mut layout = array();
        layout.cells[1] = BBox::new(
            Point::new(Nm::new(45_500_000), Nm::new(5_000_000)),
            Point::new(Nm::new(85_500_000), Nm::new(35_000_000)),
        )
        .expect("a cell is a box");
        let report = check(&layout, &Limits::default());
        let rows = report
            .findings
            .iter()
            .filter(|finding| finding.rule == "panel.board_to_board")
            .count();
        assert_eq!(rows, 1, "one problem, one row");
        let finding = &report.findings[0];
        assert_eq!(finding.measured_nm, 500_000);
    }

    #[test]
    fn missing_fiducials_and_bad_images_are_named() {
        let mut layout = array();
        layout.fiducials.truncate(2);
        layout.bad = 2;
        let report = check(&layout, &Limits::default());
        assert!(rules(&report).contains(&"panel.fiducial_count"));
        let bad = report
            .findings
            .iter()
            .find(|finding| finding.rule == "panel.bad_board")
            .expect("a marked image is recorded");
        assert_eq!(bad.severity, Severity::Info);
        assert_eq!(bad.measured_nm, 2_000_000);
    }

    #[test]
    fn an_array_without_fiducials_is_not_asked_for_them() {
        let mut layout = array();
        layout.fiducials_enabled = false;
        layout.fiducials.clear();
        let report = check(&layout, &Limits::default());
        assert!(
            !rules(&report).contains(&"panel.fiducial_count"),
            "a mark nobody asked for is not a finding"
        );
    }

    #[test]
    fn the_report_is_ordered_the_same_way_twice() {
        let mut layout = array();
        layout.rail_mm = 1.0;
        layout.tab_mm = 1.0;
        layout.vscore_mm = 0.1;
        layout.mouse_bite_mm = 0.1;
        layout.fiducials.truncate(1);
        let first = check(&layout, &Limits::default());
        let second = check(&layout, &Limits::default());
        assert_eq!(first.findings, second.findings);
        let mut sorted = rules(&first);
        sorted.sort_unstable();
        assert_eq!(rules(&first), sorted, "the rows come out rule by rule");
    }
}
