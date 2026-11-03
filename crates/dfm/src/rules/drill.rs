//! drill rules.

use crate::*;

pub(crate) fn check_drills(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    for layer in &board.layers {
        if layer.kind() != LayerKind::Drill {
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
                        rule: "via.microvia_drill".to_owned(),
                        severity: Severity::Info,
                        count: 1,
                        layer: layer.name.clone(),
                        measured_nm: diameter,
                        limit_nm: low,
                        position_nm: [point.x.get(), point.y.get()],
                        message: "microvia-sized drill; laser drilling required".to_owned(),
                        sites: Vec::new(),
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
                count: 1,
                layer: layer.name.clone(),
                measured_nm: diameter,
                limit_nm: limit,
                position_nm: [point.x.get(), point.y.get()],
                message: message.to_owned(),
                sites: Vec::new(),
            });
        }
    }
}

/// Board thickness divided by drill diameter.
///
/// A deep, narrow hole cannot be plated reliably. The rule reports the drill
/// against the smallest diameter the profile's aspect limit allows, so the
/// finding points at a hole the user can change rather than at a ratio.
pub(crate) fn check_aspect(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    if profile.aspect_max <= 0.0 {
        return;
    }
    let thickness = match board.stackup.total_thickness().get() {
        0 => 1_600_000,
        value => value,
    };
    let minimum = (thickness as f64 / f64::from(profile.aspect_max)).round() as i64;

    for layer in &board.layers {
        if layer.kind() != LayerKind::Drill {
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
                rule: "via.aspect_ratio".to_owned(),
                severity: Severity::Error,
                count: 1,
                layer: layer.name.clone(),
                measured_nm: diameter,
                limit_nm: minimum,
                position_nm: [point.x.get(), point.y.get()],
                message: "drill is too deep for its diameter".to_owned(),
                sites: Vec::new(),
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
pub(crate) fn check_annular(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    if profile.annular_nm <= 0 {
        return;
    }

    let mut pads: BTreeMap<(i64, i64), Vec<(usize, usize)>> = BTreeMap::new();
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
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
        if layer.kind() != LayerKind::Drill {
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
            // One hole, one finding: the ring is a property of the hole, and
            // the pad under it is matched on whichever layer carries copper.
            // Taking the narrowest ring across the layers reports the hole at
            // its worst, which is what a fabricator has to drill.
            let mut worst: Option<(i64, &str)> = None;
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
                let annular = (pad_radius - drill_radius).max(0);
                if worst.is_none_or(|(current, _)| annular < current) {
                    worst = Some((annular, copper.name.as_str()));
                }
            }
            let Some((annular, copper_name)) = worst else {
                continue;
            };
            if annular >= profile.annular_nm {
                continue;
            }
            findings.push(Finding {
                rule: "drill.annular_ring".to_owned(),
                severity: Severity::Error,
                count: 1,
                layer: copper_name.to_owned(),
                measured_nm: annular,
                limit_nm: profile.annular_nm,
                position_nm: [point.x.get(), point.y.get()],
                message: "annular ring is narrower than the profile allows".to_owned(),
                sites: Vec::new(),
            });
        }
    }
}

/// Holes need a copper web between them as well.
pub(crate) fn check_hole_spacing(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let limit_nm = profile.hole_spacing_nm;
    if limit_nm <= 0 {
        return;
    }

    for layer in &board.layers {
        if layer.kind() != LayerKind::Drill {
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
                    rule: "drill.hole_to_hole".to_owned(),
                    severity: Severity::Error,
                    count: 1,
                    layer: layer.name.clone(),
                    measured_nm: gap.max(0),
                    limit_nm,
                    position_nm: [*x, *y],
                    message: "holes are closer than the profile allows".to_owned(),
                    sites: Vec::new(),
                });
            }
        }
    }
}
