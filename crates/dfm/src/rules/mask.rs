//! mask rules.

use crate::*;

/// Allowed range of a mask opening around the copper pad it exposes.
///
/// Two sides, not one: a mask opening smaller than the pad leaves resist on the
/// pad, and an opening far larger than the pad bleeds solder onto the board.
/// The opening is matched to the copper that best fits it — a pad of the same
/// size wins over a pour that merely covers it — and an opening with no copper
/// under it is intentional (a test point, a fiducial) and skipped.
pub(crate) fn check_mask_expansion(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let minimum = profile.mask_expansion_min_nm;
    let maximum = profile.mask_expansion_max_nm;
    if minimum <= 0 && maximum <= 0 {
        return;
    }

    for layer in &board.layers {
        if layer.kind != LayerKind::SolderMask {
            continue;
        }
        let copper = side_copper(board, layer.side);
        if copper.is_empty() {
            continue;
        }
        let tree = rstar::RTree::bulk_load(copper);
        for object in &layer.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(opening) = layer.object_bounds_geometry(object) else {
                continue;
            };
            let Some(pad) = best_match(&tree, opening) else {
                continue;
            };
            let expansion = opening_expansion_nm(opening, pad.bounds);
            let (severity, problem, limit) = if minimum > 0 && expansion < minimum {
                (Severity::Warning, "smaller", minimum)
            } else if maximum > 0 && expansion > maximum {
                (Severity::Warning, "larger", maximum)
            } else {
                continue;
            };
            findings.push(Finding {
                rule: "mask.expansion".to_owned(),
                severity,
                count: 1,
                layer: layer.name.clone(),
                measured_nm: expansion,
                limit_nm: limit,
                position_nm: [
                    (opening.min().x.get() + opening.max().x.get()) / 2,
                    (opening.min().y.get() + opening.max().y.get()) / 2,
                ],
                message: format!("solder-mask opening is {problem} than the copper pad"),
            });
        }
    }
}

/// One copper object's box, kept matchable in an R-tree.
struct Coverage {
    envelope: rstar::AABB<[f64; 2]>,
    bounds: etcharion_model::BBox,
    centre: [f64; 2],
    object: usize,
}

impl rstar::RTreeObject for Coverage {
    type Envelope = rstar::AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

/// Every copper object on the given side, by bounding box.
fn side_copper(board: &Board, side: LayerSide) -> Vec<Coverage> {
    let mut copper = Vec::new();
    for layer in &board.layers {
        if layer.kind != LayerKind::Copper || layer.side != side {
            continue;
        }
        for (object_index, object) in layer.objects.iter().enumerate() {
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            copper.push(Coverage {
                envelope: envelope_of(bounds, 0.0),
                bounds,
                centre: centre_of(bounds),
                object: object_index,
            });
        }
    }
    copper
}

fn envelope_of(bounds: etcharion_model::BBox, margin_mm: f64) -> rstar::AABB<[f64; 2]> {
    rstar::AABB::from_corners(
        [
            bounds.min().x.get() as f64 / 1e6 - margin_mm,
            bounds.min().y.get() as f64 / 1e6 - margin_mm,
        ],
        [
            bounds.max().x.get() as f64 / 1e6 + margin_mm,
            bounds.max().y.get() as f64 / 1e6 + margin_mm,
        ],
    )
}

fn centre_of(bounds: etcharion_model::BBox) -> [f64; 2] {
    [
        (bounds.min().x.get() as f64 + bounds.max().x.get() as f64) / 2e6,
        (bounds.min().y.get() as f64 + bounds.max().y.get() as f64) / 2e6,
    ]
}

fn area_mm2(bounds: etcharion_model::BBox) -> f64 {
    (bounds.max().x.get() - bounds.min().x.get()) as f64 / 1e6
        * (bounds.max().y.get() - bounds.min().y.get()) as f64
        / 1e6
}

/// The copper object that best fits an opening: closest in size, then closest
/// in place. Only boxes that intersect the opening are considered, so a shifted
/// opening is compared with the pad it actually uncovers.
fn best_match(tree: &rstar::RTree<Coverage>, opening: etcharion_model::BBox) -> Option<&Coverage> {
    let area = area_mm2(opening);
    let centre = centre_of(opening);
    tree.locate_in_envelope_intersecting(envelope_of(opening, 0.0))
        .min_by(|left, right| {
            let left_distance = (area_mm2(left.bounds) - area).abs();
            let right_distance = (area_mm2(right.bounds) - area).abs();
            left_distance.total_cmp(&right_distance).then_with(|| {
                distance_sq(left.centre, centre).total_cmp(&distance_sq(right.centre, centre))
            })
        })
}

fn distance_sq(left: [f64; 2], right: [f64; 2]) -> f64 {
    let dx = left[0] - right[0];
    let dy = left[1] - right[1];
    dx * dx + dy * dy
}

/// Per-side expansion from the two boxes.
///
/// An axis where the copper is more than twice the opening is a trace running
/// through the opening, not a pad, and is ignored so the narrower axis decides.
/// The smaller remaining delta keeps circles, rectangles and oblong pads
/// comparable.
fn opening_expansion_nm(opening: etcharion_model::BBox, copper: etcharion_model::BBox) -> i64 {
    let opening_width = opening.max().x.get() - opening.min().x.get();
    let opening_height = opening.max().y.get() - opening.min().y.get();
    let copper_width = copper.max().x.get() - copper.min().x.get();
    let copper_height = copper.max().y.get() - copper.min().y.get();
    let mut deltas = Vec::with_capacity(2);
    if copper_width <= opening_width * 2 {
        deltas.push(opening_width - copper_width);
    }
    if copper_height <= opening_height * 2 {
        deltas.push(opening_height - copper_height);
    }
    if deltas.is_empty() {
        deltas.push(opening_width - copper_width);
        deltas.push(opening_height - copper_height);
    }
    deltas.iter().copied().min().unwrap_or(0) / 2
}

/// Mask openings need a printable web between them.
pub(crate) fn check_mask_web(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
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
                // Two openings that touch are one opening, not a web.
                if gap <= 0 || gap >= limit_nm {
                    continue;
                }
                let position = layer
                    .object_points(object)
                    .first()
                    .copied()
                    .unwrap_or(Point::ORIGIN);
                findings.push(Finding {
                    rule: "mask.bridging".to_owned(),
                    severity: Severity::Warning,
                    count: 1,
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

/// Copper that sits close to a solder-mask opening without being exposed by it.
///
/// The copper an opening uncovers touches it, so the gap is zero and the pair is
/// skipped: a pad inside its own opening is the point of the opening. What this
/// rule looks for is a *neighbour* — a trace or pad that stops just short of the
/// opening, where a small registration error would expose it and bridge.
pub(crate) fn check_mask_trace_clearance(
    board: &Board,
    profile: &Profile,
    findings: &mut Vec<Finding>,
) {
    use rstar::RTree;

    let limit_nm = profile.mask_trace_clearance_nm;
    if limit_nm <= 0 {
        return;
    }
    let limit = limit_nm as f64 / 1e6;

    for layer in &board.layers {
        if layer.kind != LayerKind::SolderMask {
            continue;
        }
        let copper = side_copper(board, layer.side);
        if copper.is_empty() {
            continue;
        }
        let tree = RTree::bulk_load(copper);
        // One finding per layer counts copper *features*, not pairs: a single
        // trace beside ten openings is one problem to fix.
        let mut neighbours: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
        let mut closest: Option<(i64, [i64; 2])> = None;
        for object in &layer.objects {
            let opening = object_ring(layer, object);
            if opening.len() < 3 {
                continue;
            }
            let Some(bounds) = bounds_of(&opening) else {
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
            for neighbour in tree.locate_in_envelope_intersecting(query) {
                let Some(gap) = ring_gap_to_box(&opening, neighbour.bounds) else {
                    continue;
                };
                // Zero is the exposed pad itself; beyond the limit is fine.
                if gap <= 0 || gap >= limit_nm {
                    continue;
                }
                neighbours.insert(neighbour.object);
                let position = [
                    (bounds.min().x.get() + bounds.max().x.get()) / 2,
                    (bounds.min().y.get() + bounds.max().y.get()) / 2,
                ];
                if closest.is_none_or(|(current, _)| gap < current) {
                    closest = Some((gap, position));
                }
            }
        }
        if let Some((gap, position)) = closest {
            findings.push(Finding {
                rule: "mask.trace_clearance".to_owned(),
                severity: Severity::Warning,
                count: neighbours.len(),
                layer: layer.name.clone(),
                measured_nm: gap,
                limit_nm,
                position_nm: position,
                message: "copper is close to a solder-mask opening".to_owned(),
            });
        }
    }
}

/// Distance from a ring to the nearest edge of a box, never negative.
fn ring_gap_to_box(ring: &[etcharion_model::Point], bounds: etcharion_model::BBox) -> Option<i64> {
    let mut best = i64::MAX;
    for (a, b) in ring_segments(ring) {
        let dx = (a.x.get().min(b.x.get()) - bounds.max().x.get())
            .max(bounds.min().x.get() - a.x.get().max(b.x.get()))
            .max(0);
        let dy = (a.y.get().min(b.y.get()) - bounds.max().y.get())
            .max(bounds.min().y.get() - a.y.get().max(b.y.get()))
            .max(0);
        best = best.min(dx.max(dy));
    }
    (best != i64::MAX).then_some(best)
}
