//! drill rules.

use crate::*;

/// One hole the drill rules judge.
struct DrillHole<'a> {
    /// Index of the layer it sits on.
    layer: usize,
    /// The layer's name, which a finding reports.
    name: &'a str,
    /// Its centre.
    point: Point,
    /// Its diameter.
    diameter: Nm,
    /// Plating the drill file records, or `Unknown`.
    plating: etcharion_model::Plating,
    /// Hole class the drill file records, or `Unknown`.
    hole: etcharion_model::HoleKind,
}

/// Every hole on the board's drill layers, in file order.
///
/// A hole is a drill-layer object with a position and a circular aperture;
/// anything else on the layer is not a drill this build can measure. All four
/// drill rules walk the same set, so the skip lives here once.
fn drill_holes(board: &Board) -> impl Iterator<Item = DrillHole<'_>> {
    board
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.kind() == LayerKind::Drill)
        .flat_map(|(index, layer)| {
            layer.objects.iter().filter_map(move |object| {
                let point = *layer.object_points(object).first()?;
                let etcharion_model::ApertureShape::Circle { diameter } =
                    layer.apertures.get(&object.aperture)?.shape
                else {
                    return None;
                };
                Some(DrillHole {
                    layer: index,
                    name: layer.name.as_str(),
                    point,
                    diameter,
                    plating: layer
                        .drill_tools
                        .get(&object.aperture)
                        .map_or(etcharion_model::Plating::Unknown, |tool| tool.plating),
                    hole: layer
                        .drill_tools
                        .get(&object.aperture)
                        .map_or(etcharion_model::HoleKind::Unknown, |tool| tool.hole),
                })
            })
        })
}

pub(crate) fn check_drills(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    if profile.drill_min_nm == 0 && profile.drill_max_nm == 0 {
        return;
    }
    // Asked once: the answer is a property of the board, and asking inside
    // the object loop recounted every layer for every hole.
    let multilayer = copper_layers(board).count() >= 4;
    for hole in drill_holes(board) {
        let diameter = hole.diameter.get();
        let minimum = if multilayer {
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
        if multilayer
            && let (Some(low), Some(high)) = (profile.microvia_min_nm, profile.microvia_max_nm)
            && (low..=high).contains(&diameter)
        {
            findings.push(Finding {
                rule: "via.microvia_drill".to_owned(),
                severity: Severity::Info,
                count: 1,
                layer: hole.name.to_owned(),
                layer_index: Some(hole.layer),
                measured_nm: diameter,
                limit_nm: low,
                position_nm: [hole.point.x.get(), hole.point.y.get()],
                message: "microvia-sized drill; laser drilling required".to_owned(),
                sites: Vec::new(),
            });
            continue;
        }

        let (limit, severity, message) = if below_minimum(diameter, minimum) {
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
        findings.push(Finding {
            rule: "drill.diameter".to_owned(),
            severity,
            count: 1,
            layer: hole.name.to_owned(),
            layer_index: Some(hole.layer),
            measured_nm: diameter,
            limit_nm: limit,
            position_nm: [hole.point.x.get(), hole.point.y.get()],
            message: message.to_owned(),
            sites: Vec::new(),
        });
    }
}

/// A via drill outside the range the fabricator quotes.
///
/// Only a hole the drill file marks as a via is judged: a component lead and a
/// mounting hole have their own range, and a file without tool metadata cannot
/// tell them apart, so the rule stays quiet rather than guessing.
pub(crate) fn check_via_diameter(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    if profile.via_min_nm <= 0 && profile.via_max_nm <= 0 {
        return;
    }
    for hole in drill_holes(board) {
        if hole.hole != etcharion_model::HoleKind::Via {
            continue;
        }
        let diameter = hole.diameter.get();
        let (limit, field, comparison) =
            if profile.via_min_nm > 0 && below_minimum(diameter, profile.via_min_nm) {
                (profile.via_min_nm, "via_min_nm", "smaller than")
            } else if profile.via_max_nm > 0 && diameter > profile.via_max_nm {
                (profile.via_max_nm, "via_max_nm", "larger than")
            } else {
                continue;
            };
        findings.push(Finding {
            rule: "via.diameter".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: hole.name.to_owned(),
            layer_index: Some(hole.layer),
            measured_nm: diameter,
            limit_nm: limit,
            position_nm: [hole.point.x.get(), hole.point.y.get()],
            message: format!(
                "via drill {} mm is {comparison} the profile limit {} mm ({})",
                mm(diameter),
                mm(limit),
                profile.source_text(field)
            ),
            sites: Vec::new(),
        });
    }
}

/// The microvia aspect ratio, when the pads and the stackup give the depth.
///
/// IPC-2226A states the limit as dielectric depth over microvia diameter. The
/// drill file gives only the diameter, so the span is derived from the copper
/// pads that share the hit's point and the depth is the stackup rows between
/// the first and last of those layers. A hit with copper on one layer has no
/// span; a span with no usable stackup has an unknown depth. The index is built
/// once per run, not once per drill. A hole is recognised as a microvia only
/// when the profile carries the laser range; without it the rule stays quiet
/// rather than guessing from a diameter.
pub(crate) fn check_microvia_aspect(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    if profile.microvia_aspect_max <= 0.0 || copper_layers(board).count() <= 2 {
        return;
    }
    let (Some(low), Some(high)) = (profile.microvia_min_nm, profile.microvia_max_nm) else {
        return;
    };
    let spans = ViaSpanIndex::new(board);
    for hole in drill_holes(board) {
        if hole.hole != etcharion_model::HoleKind::Via {
            continue;
        }
        let diameter = hole.diameter.get();
        if !(low..=high).contains(&diameter) {
            continue;
        }
        let span = spans.span(hole.point);
        let (message, measured_nm, limit_nm, severity) = match span {
            DerivedSpan::NoSpan => (
                format!(
                    "microvia aspect not measured: no span (copper at this point is on one layer or none; the profile allows {:.2}:1; {})",
                    profile.microvia_aspect_max,
                    profile.source_text("microvia_aspect_max")
                ),
                diameter,
                0,
                Severity::Info,
            ),
            DerivedSpan::Unknown => (
                format!(
                    "microvia aspect not measured: unknown depth (no stackup) (the profile allows {:.2}:1; {})",
                    profile.microvia_aspect_max,
                    profile.source_text("microvia_aspect_max")
                ),
                diameter,
                0,
                Severity::Info,
            ),
            DerivedSpan::Layers {
                first,
                last,
                depth_nm,
            } => {
                let aspect = depth_nm as f64 / diameter as f64;
                if aspect <= f64::from(profile.microvia_aspect_max) {
                    continue;
                }
                let first_name = board
                    .layers
                    .get(first)
                    .map_or("?", |layer| layer.name.as_str());
                let last_name = board
                    .layers
                    .get(last)
                    .map_or("?", |layer| layer.name.as_str());
                let allowed =
                    (diameter as f64 * f64::from(profile.microvia_aspect_max)).round() as i64;
                (
                    format!(
                        "microvia aspect {aspect:.2}:1 over span {first_name}–{last_name} ({:.3} mm deep, {:.3} mm diameter) exceeds the profile's {:.2}:1 ({})",
                        mm(depth_nm),
                        mm(diameter),
                        profile.microvia_aspect_max,
                        profile.source_text("microvia_aspect_max")
                    ),
                    depth_nm,
                    allowed,
                    Severity::Error,
                )
            }
        };
        findings.push(Finding {
            rule: "via.microvia_aspect".to_owned(),
            severity,
            count: 1,
            layer: hole.name.to_owned(),
            layer_index: Some(hole.layer),
            measured_nm,
            limit_nm,
            position_nm: [hole.point.x.get(), hole.point.y.get()],
            message,
            sites: Vec::new(),
        });
    }
}

/// A microvia land below the fabricator's guideline.
///
/// The capture land is the pad on the outermost copper layer of the derived
/// span and the target land is the pad on the innermost one. The numbers are
/// NCAB's HDI guideline, one fabricator's class-dependent advice, not an IPC
/// value; every check is separate and fires only when its profile field is set.
/// A span that cannot be derived is reported once with a count, not once per
/// hole.
pub(crate) fn check_microvia_land(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let capture_limit = profile.microvia_capture_min_nm;
    let target_limit = profile.microvia_target_min_nm;
    let diameter_min = profile.microvia_diameter_min_nm;
    let diameter_max = profile.microvia_diameter_max_nm;
    if capture_limit <= 0 && target_limit <= 0 && diameter_min <= 0 && diameter_max <= 0 {
        return;
    }
    if copper_layers(board).count() <= 2 {
        return;
    }
    // The aspect range is the model's only marker of a laser-drilled hole; when
    // it is set, a hole outside it is a through via or a mechanical drill and
    // is not a microvia candidate.
    let diameter_range = match (profile.microvia_min_nm, profile.microvia_max_nm) {
        (Some(low), Some(high)) => Some(low..=high),
        _ => None,
    };
    let spans = ViaSpanIndex::new(board);
    let mut unmeasured = [0usize; 2];
    let mut first_at = [[0, 0]; 2];
    for hole in drill_holes(board) {
        if hole.hole != etcharion_model::HoleKind::Via {
            continue;
        }
        let diameter = hole.diameter.get();
        if let Some(range) = &diameter_range
            && !range.contains(&diameter)
        {
            continue;
        }
        match spans.span(hole.point) {
            DerivedSpan::NoSpan => count_unmeasured(&mut unmeasured, &mut first_at, 0, &hole),
            DerivedSpan::Unknown => count_unmeasured(&mut unmeasured, &mut first_at, 1, &hole),
            DerivedSpan::Layers { first, last, .. } => {
                if let Some(finding) = land_finding(
                    board,
                    profile,
                    &spans,
                    &hole,
                    first,
                    capture_limit,
                    "capture",
                ) {
                    findings.push(finding);
                }
                if let Some(finding) =
                    land_finding(board, profile, &spans, &hole, last, target_limit, "target")
                {
                    findings.push(finding);
                }
                check_guideline_drill(
                    profile,
                    &hole,
                    diameter,
                    diameter_min,
                    diameter_max,
                    findings,
                );
            }
        }
    }
    for (index, what) in [(0, "no span"), (1, "unknown depth (no stackup)")] {
        let count = unmeasured[index];
        if count == 0 {
            continue;
        }
        findings.push(Finding {
            rule: "via.microvia_land".to_owned(),
            severity: Severity::Info,
            count,
            layer: String::new(),
            layer_index: None,
            measured_nm: 0,
            limit_nm: 0,
            position_nm: first_at[index],
            message: format!(
                "{count} microvia land{} not measured: {what}",
                if count == 1 { "" } else { "s" }
            ),
            sites: Vec::new(),
        });
    }
}

/// Counts a hole whose span the land rule cannot establish.
fn count_unmeasured(
    counts: &mut [usize; 2],
    first_at: &mut [[i64; 2]; 2],
    index: usize,
    hole: &DrillHole<'_>,
) {
    if counts[index] == 0 {
        first_at[index] = [hole.point.x.get(), hole.point.y.get()];
    }
    counts[index] += 1;
}

/// Compares one land (capture or target) with its guideline.
fn land_finding(
    board: &Board,
    profile: &Profile,
    spans: &ViaSpanIndex<'_>,
    hole: &DrillHole<'_>,
    layer: usize,
    limit: i64,
    which: &str,
) -> Option<Finding> {
    if limit <= 0 {
        return None;
    }
    let land = spans.pad_diameter(layer, hole.point)?;
    if !below_minimum(land, limit) {
        return None;
    }
    let field = if which == "capture" {
        "microvia_capture_min_nm"
    } else {
        "microvia_target_min_nm"
    };
    let name = board.layers.get(layer).map_or("?", |row| row.name.as_str());
    Some(Finding {
        rule: "via.microvia_land".to_owned(),
        severity: Severity::Error,
        count: 1,
        layer: name.to_owned(),
        layer_index: Some(layer),
        measured_nm: land,
        limit_nm: limit,
        position_nm: [hole.point.x.get(), hole.point.y.get()],
        message: format!(
            "microvia {which} land on {name} is {} mm, below the {} mm minimum ({})",
            mm(land),
            mm(limit),
            profile.source_text(field)
        ),
        sites: Vec::new(),
    })
}

/// Compares a microvia drill with the guideline's finished diameter range.
fn check_guideline_drill(
    profile: &Profile,
    hole: &DrillHole<'_>,
    diameter: i64,
    minimum: i64,
    maximum: i64,
    findings: &mut Vec<Finding>,
) {
    let (field, limit, comparison) = if minimum > 0 && below_minimum(diameter, minimum) {
        ("microvia_diameter_min_nm", minimum, "smaller than")
    } else if maximum > 0 && diameter > maximum {
        ("microvia_diameter_max_nm", maximum, "larger than")
    } else {
        return;
    };
    findings.push(Finding {
        rule: "via.microvia_land".to_owned(),
        severity: Severity::Error,
        count: 1,
        layer: hole.name.to_owned(),
        layer_index: Some(hole.layer),
        measured_nm: diameter,
        limit_nm: limit,
        position_nm: [hole.point.x.get(), hole.point.y.get()],
        message: format!(
            "microvia drill {} mm is {comparison} the guideline's {} mm ({})",
            mm(diameter),
            mm(limit),
            profile.source_text(field)
        ),
        sites: Vec::new(),
    });
}

/// Copper too close to an inner-layer plated hole.
pub(crate) fn check_pth_clearance(
    board: &Board,
    profile: &Profile,
    connectivity: Option<&Connectivity>,
    findings: &mut Vec<Finding>,
) {
    check_hole_clearance(
        board,
        profile,
        HoleRule {
            plating: etcharion_model::Plating::Plated,
            inner_only: true,
            rule: "copper.pth_clearance",
            field: "pth_clearance_inner_nm",
        },
        connectivity,
        findings,
    );
}

/// Copper too close to a non-plated hole, on every copper layer.
pub(crate) fn check_npth_clearance(
    board: &Board,
    profile: &Profile,
    connectivity: Option<&Connectivity>,
    findings: &mut Vec<Finding>,
) {
    check_hole_clearance(
        board,
        profile,
        HoleRule {
            plating: etcharion_model::Plating::NonPlated,
            inner_only: false,
            rule: "copper.npth_clearance",
            field: "npth_clearance_nm",
        },
        connectivity,
        findings,
    );
}

/// What separates the two hole-clearance rules.
struct HoleRule<'a> {
    /// Plating the rule judges.
    plating: etcharion_model::Plating,
    /// Whether only inner copper layers are checked.
    inner_only: bool,
    /// Rule id a finding carries.
    rule: &'a str,
    /// Profile field that holds the limit.
    field: &'a str,
}

/// Shared body of the two hole-clearance rules.
fn check_hole_clearance(
    board: &Board,
    profile: &Profile,
    spec: HoleRule<'_>,
    connectivity: Option<&Connectivity>,
    findings: &mut Vec<Finding>,
) {
    let limit_nm = match spec.field {
        "pth_clearance_inner_nm" => profile.pth_clearance_inner_nm,
        _ => profile.npth_clearance_nm,
    };
    if limit_nm <= 0 {
        return;
    }
    let holes: Vec<DrillHole<'_>> = drill_holes(board)
        .filter(|hole| hole.plating == spec.plating)
        .collect();
    let kind = if spec.inner_only {
        "plated"
    } else {
        "non-plated"
    };
    let margin = Nm::new(limit_nm).to_mm();
    for (layer_index, layer) in board.layers.iter().enumerate() {
        let inner = spec.inner_only && layer.side != LayerSide::Inner;
        if layer.kind() != LayerKind::Copper || inner {
            continue;
        }
        let tree = rstar::RTree::bulk_load(index_layer(
            layer,
            layer_index,
            margin,
            &[
                ObjectKind::Trace,
                ObjectKind::Arc,
                ObjectKind::Flash,
                ObjectKind::Region,
            ],
        ));
        if tree.size() == 0 {
            continue;
        }
        for hole in &holes {
            let radius = hole.diameter.get() / 2;
            let reach = Nm::new(radius + limit_nm).to_mm();
            let query = rstar::AABB::from_corners(
                [hole.point.x.to_mm() - reach, hole.point.y.to_mm() - reach],
                [hole.point.x.to_mm() + reach, hole.point.y.to_mm() + reach],
            );
            let hits = tree
                .locate_in_envelope_intersecting(query)
                .collect::<Vec<_>>();
            // The pad the hole belongs to: a plated hole is surrounded by its
            // own copper, and that copper is not a clearance violation. The
            // smallest flash holding the centre is the pad; its net, when the
            // run knows nets, is the hole's net.
            let pad = hits
                .iter()
                .filter(|item| {
                    item.object.kind == ObjectKind::Flash && point_in_ring(hole.point, &item.ring)
                })
                .min_by_key(|item| {
                    u128::from(item.bounds.width().get().unsigned_abs())
                        * u128::from(item.bounds.height().get().unsigned_abs())
                });
            let hole_nets = match (connectivity, pad) {
                (Some(connectivity), Some(pad)) => connectivity
                    .group(layer_index, pad.index)
                    .map(|group| group.nets.clone())
                    .unwrap_or_default(),
                _ => std::collections::BTreeSet::new(),
            };
            let pad_index = pad.map(|pad| pad.index);
            let mut worst: Option<i64> = None;
            for item in hits {
                if pad_index == Some(item.index) {
                    continue;
                }
                if !hole_nets.is_empty()
                    && connectivity
                        .and_then(|connectivity| connectivity.group(layer_index, item.index))
                        .is_some_and(|group| group.nets.iter().any(|net| hole_nets.contains(net)))
                {
                    continue;
                }
                let Some(gap) = ring_to_hole(&item.ring, item.object, hole.point, radius) else {
                    continue;
                };
                if worst.is_none_or(|current| gap < current) {
                    worst = Some(gap);
                }
            }
            let Some(gap) = worst else {
                continue;
            };
            if !below_minimum(gap, limit_nm) {
                continue;
            }
            findings.push(Finding {
                rule: spec.rule.to_owned(),
                severity: Severity::Error,
                count: 1,
                layer: layer.name.clone(),
                layer_index: Some(layer_index),
                measured_nm: gap,
                limit_nm,
                position_nm: [hole.point.x.get(), hole.point.y.get()],
                message: format!(
                    "copper is {} mm from a {kind} hole; the profile requires {} mm ({})",
                    mm(gap),
                    mm(limit_nm),
                    profile.source_text(spec.field)
                ),
                sites: Vec::new(),
            });
        }
    }
}

/// The gap between one copper object and a circular hole.
fn ring_to_hole(
    ring: &[Point],
    object: &etcharion_model::GraphicObject,
    centre: Point,
    radius: i64,
) -> Option<i64> {
    if ring.is_empty() {
        return None;
    }
    let closed = matches!(
        object.kind,
        ObjectKind::Flash | ObjectKind::Region | ObjectKind::Polygon
    );
    if closed && point_in_ring(centre, ring) {
        return Some(0);
    }
    let mut best = i64::MAX;
    for (a, b) in segments(ring) {
        best = best.min(segment_distance(a, b, centre, centre));
    }
    if best == i64::MAX {
        return None;
    }
    Some((best - radius - object.width.get() / 2).max(0))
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

    for hole in drill_holes(board) {
        let diameter = hole.diameter.get();
        if !below_minimum(diameter, minimum) {
            continue;
        }
        findings.push(Finding {
            rule: "via.aspect_ratio".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: hole.name.to_owned(),
            layer_index: Some(hole.layer),
            measured_nm: diameter,
            limit_nm: minimum,
            position_nm: [hole.point.x.get(), hole.point.y.get()],
            message: "drill is too deep for its diameter".to_owned(),
            sites: Vec::new(),
        });
    }
}

/// Minimum copper web between a drilled hole and its pad.
///
/// Pads and drills share a centre in every format this build reads, so the rule
/// is a lookup by position rather than a containment test. A pad whose shape
/// has no single radius — a polygon, an outline, a macro — is skipped instead of
/// guessed at.
///
/// The limit is chosen per copper layer. External copper follows IPC-6012's
/// external ring and an inner layer its smaller internal ring, so the rule
/// compares each ring with the limit that applies to the layer carrying it and
/// reports the worst violation, not the narrowest ring.
pub(crate) fn check_annular(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let external_limit = profile.annular_nm;
    let inner_limit = profile.annular_multilayer_nm.unwrap_or(profile.annular_nm);
    if external_limit <= 0 && inner_limit <= 0 {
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

    for hole in drill_holes(board) {
        let drill_radius = hole.diameter.get() / 2;
        let Some(candidates) = pads.get(&(hole.point.x.get(), hole.point.y.get())) else {
            // A hole with no copper at its centre is not a thin ring: there is
            // no ring at all. Reporting it as `drill.annular_ring` with a
            // measured zero hid it among the rings that are merely too narrow,
            // and skipping it hid the hole entirely.
            findings.push(Finding {
                rule: "drill.no_pad".to_owned(),
                severity: Severity::Error,
                count: 1,
                layer: hole.name.to_owned(),
                layer_index: Some(hole.layer),
                measured_nm: 0,
                limit_nm: if external_limit > 0 {
                    external_limit
                } else {
                    inner_limit
                },
                position_nm: [hole.point.x.get(), hole.point.y.get()],
                message: "drill has no pad on any copper layer".to_owned(),
                sites: Vec::new(),
            });
            continue;
        };
        // One hole, one finding. Each ring is judged against the limit that
        // applies to its own layer, and the most negative excess wins: a hole
        // whose outer ring is fine but whose inner ring is too thin reports the
        // inner layer, and the other way round. Taking the narrowest ring
        // against one board-wide limit hid an outer ring that broke a larger
        // external limit.
        let mut worst: Option<(i64, usize, i64)> = None;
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
            // The sheet quotes a via ring separately: a via is not held to
            // the wider pad ring a component hole needs.
            let via = hole.hole == etcharion_model::HoleKind::Via;
            let limit = if via && profile.annular_via_nm > 0 {
                profile.annular_via_nm
            } else if copper.side == LayerSide::Inner {
                inner_limit
            } else {
                external_limit
            };
            if limit <= 0 {
                continue;
            }
            let annular = (pad_radius - drill_radius).max(0);
            let excess = annular - limit;
            if worst.is_none_or(|(current, _, _)| excess < current) {
                worst = Some((excess, *layer_index, limit));
            }
        }
        let Some((excess, copper_index, limit_nm)) = worst else {
            continue;
        };
        if excess >= 0 {
            continue;
        }
        let Some(copper) = board.layers.get(copper_index) else {
            continue;
        };
        findings.push(Finding {
            rule: "drill.annular_ring".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: copper.name.clone(),
            layer_index: Some(copper_index),
            measured_nm: excess + limit_nm,
            limit_nm,
            position_nm: [hole.point.x.get(), hole.point.y.get()],
            message: "annular ring is narrower than the profile allows".to_owned(),
            sites: Vec::new(),
        });
    }
}

/// One drilled hole in the spacing tree.
struct Hole {
    envelope: rstar::AABB<[f64; 2]>,
    x: i64,
    y: i64,
    radius: i64,
    index: usize,
}

impl rstar::RTreeObject for Hole {
    type Envelope = rstar::AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

/// Holes need a copper web between them as well.
///
/// The pair search is a box tree, not two nested loops: a board with ten
/// thousand vias compared every one with every other, and the rule only has to
/// look as far as the limit plus both radii.
pub(crate) fn check_hole_spacing(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let limit_nm = profile.hole_spacing_nm;
    if limit_nm <= 0 {
        return;
    }

    // The rules compare holes within one drill layer, so the stream is grouped
    // back by layer; `drill_holes` yields a layer's holes together anyway.
    let mut holes = Vec::new();
    let mut layer: Option<(usize, &str)> = None;
    for hole in drill_holes(board) {
        if layer.is_some_and(|(index, _)| index != hole.layer)
            && let Some((index, name)) = layer.take()
        {
            check_spacing(std::mem::take(&mut holes), index, name, limit_nm, findings);
        }
        layer.get_or_insert((hole.layer, hole.name));
        holes.push(Hole {
            envelope: rstar::AABB::from_point([hole.point.x.to_mm(), hole.point.y.to_mm()]),
            x: hole.point.x.get(),
            y: hole.point.y.get(),
            radius: hole.diameter.get() / 2,
            index: holes.len(),
        });
    }
    if let Some((index, name)) = layer {
        check_spacing(holes, index, name, limit_nm, findings);
    }
}

/// Compares the holes of one drill layer with each other.
fn check_spacing(
    holes: Vec<Hole>,
    layer_index: usize,
    layer: &str,
    limit_nm: i64,
    findings: &mut Vec<Finding>,
) {
    if holes.len() < 2 {
        return;
    }
    let limit = Nm::new(limit_nm).to_mm();
    let widest = holes.iter().map(|hole| hole.radius).max().unwrap_or(0);
    let tree = rstar::RTree::bulk_load(holes);

    for hole in tree.iter() {
        // Every hole whose box can come within the limit, whatever its
        // own size: the widest radius covers the rest.
        let reach = Nm::new(hole.radius + widest).to_mm() + limit;
        let centre = [Nm::new(hole.x).to_mm(), Nm::new(hole.y).to_mm()];
        let query = rstar::AABB::from_corners(
            [centre[0] - reach, centre[1] - reach],
            [centre[0] + reach, centre[1] + reach],
        );
        for other in tree.locate_in_envelope_intersecting(query) {
            // Each pair once: the hole that comes first in the file reports
            // it, whatever order the tree hands the neighbour back in.
            if other.index <= hole.index {
                continue;
            }
            let dx = i128::from(hole.x) - i128::from(other.x);
            let dy = i128::from(hole.y) - i128::from(other.y);
            let distance = ((dx * dx + dy * dy) as f64).sqrt() as i64;
            let gap = distance - hole.radius - other.radius;
            if !below_minimum(gap, limit_nm) {
                continue;
            }
            findings.push(Finding {
                rule: "drill.hole_to_hole".to_owned(),
                severity: Severity::Error,
                count: 1,
                layer: layer.to_owned(),
                layer_index: Some(layer_index),
                measured_nm: gap.max(0),
                limit_nm,
                position_nm: [hole.x, hole.y],
                message: "holes are closer than the profile allows".to_owned(),
                sites: Vec::new(),
            });
        }
    }
}
