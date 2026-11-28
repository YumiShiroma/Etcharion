//! Stackup rules.
//!
//! A stackup is data, not geometry: the dielectric rows carry the press-out
//! thickness the fabricator has to hold. The rule here reads those rows; it
//! cannot see the laminate as built, so it checks the drawing, not the board
//! that comes back.

use etcharion_model::{Board, StackupKind};

use crate::*;

/// The thinnest dielectric row between two adjacent copper layers is below the
/// profile's minimum press-out thickness.
///
/// IPC-6012F gives 0.065 mm for class 2 and 3 on drawings first released after
/// 2024-01-01; a pre-2024 drawing keeps 0.090 mm, which the profile carries as
/// a raised field. A stackup with no dielectric row between a copper pair, or
/// with a zero-thickness dielectric row, cannot be measured: one info finding
/// says so instead of staying silent.
pub(crate) fn check_stackup_dielectric(
    board: &Board,
    profile: &Profile,
    findings: &mut Vec<Finding>,
) {
    if profile.dielectric_min_nm <= 0 {
        return;
    }
    let rows = &board.stackup.layers;
    let copper = rows
        .iter()
        .filter(|row| row.kind == StackupKind::Copper)
        .count();
    let mut between = Vec::new();
    let mut pairs = Vec::new();
    let mut upper: Option<&etcharion_model::StackupLayer> = None;
    for row in rows {
        if row.kind == StackupKind::Copper {
            if let Some(top) = upper {
                pairs.push((top, row, std::mem::take(&mut between)));
            }
            upper = Some(row);
        } else {
            between.push(row);
        }
    }

    let no_thickness = copper < 2
        || pairs
            .iter()
            .any(|(_, _, rows)| rows.is_empty() || rows.iter().any(|row| row.thickness_nm <= 0));
    if no_thickness {
        findings.push(Finding {
            rule: "stackup.dielectric".to_owned(),
            severity: Severity::Info,
            count: 1,
            layer: String::new(),
            layer_index: None,
            measured_nm: 0,
            limit_nm: profile.dielectric_min_nm,
            position_nm: [0, 0],
            message: "stackup has no dielectric thicknesses".to_owned(),
            sites: Vec::new(),
        });
        return;
    }

    let mut violations = 0usize;
    let mut thinnest: Option<(i64, String, String)> = None;
    for (top, bottom, rows) in pairs {
        for row in rows {
            if row.thickness_nm >= profile.dielectric_min_nm {
                continue;
            }
            violations += 1;
            if thinnest
                .as_ref()
                .is_none_or(|(value, _, _)| row.thickness_nm < *value)
            {
                thinnest = Some((row.thickness_nm, top.name.clone(), bottom.name.clone()));
            }
        }
    }
    let Some((measured, top, bottom)) = thinnest else {
        return;
    };
    findings.push(Finding {
        rule: "stackup.dielectric".to_owned(),
        severity: Severity::Error,
        count: violations,
        layer: String::new(),
        layer_index: None,
        measured_nm: measured,
        limit_nm: profile.dielectric_min_nm,
        position_nm: [0, 0],
        message: format!(
            "thinnest dielectric {top}–{bottom} is {} mm, below the {} mm minimum ({})",
            mm(measured),
            mm(profile.dielectric_min_nm),
            profile.source_text("dielectric_min_nm")
        ),
        sites: Vec::new(),
    });
}
