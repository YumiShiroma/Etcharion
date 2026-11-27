//! mask rules.

use crate::*;

/// Allowed range of a mask opening around the copper pad it exposes.
///
/// Two sides, not one: a mask opening smaller than the pad leaves resist on the
/// pad, and an opening far larger than the pad bleeds solder onto the board.
/// The opening is matched to the copper whose outline contains it or is contained
/// by it — a pad that fills the opening wins over a trace that merely crosses
/// it — and an opening with no copper under it is intentional (a test point, a
/// fiducial) and skipped.
pub(crate) fn check_mask_expansion(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let minimum = profile.mask_expansion_min_nm;
    // Stage 1 copied the one published value into both fields. That mirrored
    // maximum is not a second limit: it would reject every opening wider than
    // the nominal. The stored profile is left untouched; the rule treats the
    // mirror as unset until the user writes a maximum of their own.
    let maximum = effective_maximum(profile, minimum);
    // Zero on both sides is an unset parameter, not a limit: the profile does
    // not quote mask expansion, so only a negative expansion is reported. A
    // negative expansion is a mask-defined pad or resist on copper; the message
    // names the intentional case.

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::SolderMask {
            continue;
        }
        let copper = side_copper(board, layer.side, 0.0);
        if copper.is_empty() {
            continue;
        }
        let tree = rstar::RTree::bulk_load(copper);
        for object in &layer.objects {
            // A clear polarity object is a hole in the film, not an opening:
            // the reader normally resolves and drops it, but the rule must not
            // measure one that reached the model another way.
            if object.kind != ObjectKind::Flash || object.clear {
                continue;
            }
            let Some(opening) = layer.object_bounds_geometry(object) else {
                continue;
            };
            let Some(pad) = best_match(&tree, layer, object) else {
                continue;
            };
            let Some(pad_bounds) = bounds_of_item(pad) else {
                continue;
            };
            let expansion = opening_expansion_nm(opening, pad_bounds);
            // An opening below the pad is always wrong, even when the profile
            // quotes no minimum; otherwise the minimum is compared with the
            // rounding allowance.
            let below_the_minimum = if minimum > 0 {
                expansion < minimum - MASK_EXPANSION_TOLERANCE_NM
            } else {
                expansion < 0
            };
            let (severity, problem, limit) = if below_the_minimum {
                (Severity::Warning, "smaller", minimum)
            } else if maximum > 0 && expansion > maximum + MASK_EXPANSION_TOLERANCE_NM {
                (Severity::Warning, "larger", maximum)
            } else {
                continue;
            };
            findings.push(Finding {
                rule: "mask.expansion".to_owned(),
                severity,
                count: 1,
                layer: layer.name.clone(),
                layer_index: Some(layer_index),
                measured_nm: expansion,
                limit_nm: limit,
                position_nm: [
                    (opening.min().x.get() + opening.max().x.get()) / 2,
                    (opening.min().y.get() + opening.max().y.get()) / 2,
                ],
                message: if expansion < 0 {
                    "solder-mask opening is smaller than the copper pad; a mask-defined pad is intentional, otherwise resist covers the pad".to_owned()
                } else {
                    format!("solder-mask opening is {problem} than the copper pad")
                },
                sites: Vec::new(),
            });
        }
    }
}

/// Rounding allowance for a mask expansion, in nanometres.
///
/// The template publishes 0.025 mm. A Gerber file keeps four decimals, so the
/// same nominal can arrive as 0.0249 or 0.0251 mm once the aperture has been
/// converted to nanometres; 2 µm covers that rounding on any pad edge and is
/// still far below a manufacturing step (the published mask values move in
/// 25 µm increments), so a measurement within 2 µm of a limit is at the limit.
const MASK_EXPANSION_TOLERANCE_NM: i64 = 2_000;

/// The upper limit the rule should apply.
///
/// A template value that was mirrored into both fields by an older build is
/// one number, not a range: the maximum is unset until the user edits it and
/// the profile records that edit as manual.
fn effective_maximum(profile: &Profile, minimum: i64) -> i64 {
    let maximum = profile.mask_expansion_max_nm;
    if maximum <= 0 {
        return 0;
    }
    let mirrored = maximum == minimum
        && matches!(
            profile.sources.get("mask_expansion_max_nm"),
            Some(ValueSource::Template { .. })
        );
    if mirrored { 0 } else { maximum }
}

/// Every copper object on the given side, indexed by box.
///
/// The margin is the query radius: the tree only decides who is close enough to
/// measure, the measurement itself is [`crate::shape::shape_distance`].
fn side_copper(board: &Board, side: LayerSide, margin_mm: f64) -> Vec<ShapeItem<'_>> {
    let mut copper = Vec::new();
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper || layer.side != side {
            continue;
        }
        copper.extend(index_layer(
            layer,
            layer_index,
            margin_mm,
            &[
                ObjectKind::Trace,
                ObjectKind::Arc,
                ObjectKind::Region,
                ObjectKind::Flash,
            ],
        ));
    }
    copper
}

fn bounds_of_item(item: &ShapeItem<'_>) -> Option<etcharion_model::BBox> {
    item.layer.object_bounds_geometry(item.object)
}

fn centre_of(bounds: etcharion_model::BBox) -> [f64; 2] {
    [
        (bounds.min().x.get() as f64 + bounds.max().x.get() as f64) / 2e6,
        (bounds.min().y.get() as f64 + bounds.max().y.get() as f64) / 2e6,
    ]
}

/// The copper object an opening actually covers.
///
/// Ranking is cheap — flash before trace or region, then how far the opening
/// and the candidate differ per side, then centre distance — and the exact
/// shape test confirms only the best few.
/// The difference is the same signed expansion the rule reports, so the pad the
/// opening exposes wins over a trace that happens to cross it: a bounding box
/// that is long and thin has an area close to the opening's but a negative
/// expansion in its long axis, which pushed the pad out of the first places and
/// turned every 0.025 mm opening on the owner's panel into a -0.5 mm warning.
/// Doing the exact test on every box hit would put a polygon-versus-polygon
/// distance (and a pour has thousands of points) in the inner loop for nothing.
fn best_match<'tree>(
    tree: &'tree rstar::RTree<ShapeItem<'tree>>,
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
) -> Option<&'tree ShapeItem<'tree>> {
    let opening = layer.object_bounds_geometry(object)?;
    let opening_ring = object_ring(layer, object);
    let centre = centre_of(opening);
    let mut ranked = tree
        .locate_in_envelope_intersecting(crate::shape::envelope_of(opening, 0.0))
        .filter_map(|item| {
            let bounds = bounds_of_item(item)?;
            // A flash is a pad; a trace or a region only happens to cover the
            // opening. Prefer the pad when both are contained, so a short
            // trace segment inside the opening cannot report its own width.
            Some((
                item.object.kind != ObjectKind::Flash,
                opening_expansion_nm(opening, bounds).unsigned_abs(),
                distance_sq(centre_of(bounds), centre),
                item,
            ))
        })
        .collect::<Vec<_>>();
    ranked.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| left.2.total_cmp(&right.2))
    });
    // The pad an opening exposes is inside it (or the opening is inside the pad
    // for a mask-defined pad). A trace crossing the opening is neither, so the
    // containment test keeps a long thin box from standing in for the pad.
    let contained = |item: &&ShapeItem<'_>| {
        !opening_ring.is_empty()
            && !item.ring.is_empty()
            && crate::shape::contains(&opening_ring, &item.ring, object.kind, item.object.kind)
    };
    ranked
        .iter()
        .take(8)
        .find(|(_, _, _, item)| contained(item))
        .or_else(|| {
            ranked.iter().take(8).find(|(_, _, _, item)| {
                shape_distance((layer, object), (item.layer, item.object)) == Some(0)
            })
        })
        .map(|(_, _, _, item)| *item)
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
///
/// Two openings over one connected piece of copper are one opening in effect:
/// there is no mask island to print, so the pair is not a web finding. Different
/// copper groups still need the web, even when their nets happen to be equal,
/// because the sliver is a geometry problem rather than a connectivity one.
pub(crate) fn check_mask_web(
    board: &Board,
    profile: &Profile,
    connectivity: Option<&Connectivity>,
    findings: &mut Vec<Finding>,
) {
    use rstar::RTree;

    let limit_nm = profile.mask_web_nm;
    if limit_nm <= 0 {
        return;
    }
    let limit = Nm::new(limit_nm).to_mm();

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::SolderMask {
            continue;
        }
        let copper = side_copper(board, layer.side, 0.0);
        let copper_tree = RTree::bulk_load(copper);
        let mut candidates = Vec::new();
        for (index, object) in layer.objects.iter().enumerate() {
            if object.kind != ObjectKind::Flash || object.clear {
                continue;
            }
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            candidates.push(Candidate {
                envelope: rstar::AABB::from_corners(
                    [bounds.min().x.to_mm(), bounds.min().y.to_mm()],
                    [bounds.max().x.to_mm(), bounds.max().y.to_mm()],
                ),
                object: index as u32,
            });
        }
        if candidates.len() < 2 {
            continue;
        }
        let tree = RTree::bulk_load(candidates);
        for (index, object) in layer.objects.iter().enumerate() {
            if object.kind != ObjectKind::Flash || object.clear {
                continue;
            }
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                continue;
            };
            let query = rstar::AABB::from_corners(
                [
                    bounds.min().x.to_mm() - limit,
                    bounds.min().y.to_mm() - limit,
                ],
                [
                    bounds.max().x.to_mm() + limit,
                    bounds.max().y.to_mm() + limit,
                ],
            );
            for other in tree.locate_in_envelope_intersecting(query) {
                if other.object as usize <= index {
                    continue;
                }
                let Some(neighbour) = layer.objects.get(other.object as usize) else {
                    continue;
                };
                if let Some(connectivity) = connectivity
                    && let (Some(left), Some(right)) = (
                        best_match(&copper_tree, layer, object),
                        best_match(&copper_tree, layer, neighbour),
                    )
                    && connectivity.same_group(
                        left.layer_index,
                        left.index,
                        right.layer_index,
                        right.index,
                    )
                {
                    continue;
                }
                let Some(gap) = ring_distance(layer, object, neighbour) else {
                    continue;
                };
                // Two openings that touch are one opening, not a web.
                if gap <= 0 || !below_minimum(gap, limit_nm) {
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
                    count: 1,
                    layer: layer.name.clone(),
                    layer_index: Some(layer_index),
                    measured_nm: gap,
                    limit_nm,
                    position_nm: [position.x.get(), position.y.get()],
                    message: "mask openings are closer than the profile allows".to_owned(),
                    sites: Vec::new(),
                });
            }
        }
    }
}

/// Copper that sits close to a solder-mask opening without being exposed by it.
///
/// The copper an opening uncovers is expected to touch it, so that object is
/// identified first and left out: a pad inside its own opening is the point of
/// the opening, and so is every trace on the same connected piece of copper.
/// What the rule looks for is a *neighbour* — copper in another group that stops
/// just short of the opening, where a small registration error would expose it
/// and bridge. The gap is measured from edge to edge, not from box to box: a box
/// is shorter than a diagonal trace and would invent violations.
pub(crate) fn check_mask_trace_clearance(
    board: &Board,
    profile: &Profile,
    connectivity: Option<&Connectivity>,
    findings: &mut Vec<Finding>,
) {
    use rstar::RTree;

    let limit_nm = profile.mask_trace_clearance_nm;
    if limit_nm <= 0 {
        return;
    }
    let margin = Nm::new(limit_nm).to_mm();

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::SolderMask {
            continue;
        }
        let copper = side_copper(board, layer.side, margin);
        if copper.is_empty() {
            continue;
        }
        let tree = RTree::bulk_load(copper);
        // One finding per layer counts copper *features*, not pairs: a single
        // trace beside ten openings is one problem to fix.
        let mut neighbours: std::collections::BTreeSet<(String, usize)> =
            std::collections::BTreeSet::new();
        let mut closest: Option<(i64, [i64; 2])> = None;
        let mut sites: Vec<Site> = Vec::new();
        for object in layer.objects.iter().filter(|object| !object.clear) {
            let opening = object_ring(layer, object);
            if opening.len() < 3 {
                continue;
            }
            let Some(bounds) = BBox::of_points(&opening) else {
                continue;
            };
            let exposed = best_match(&tree, layer, object);
            let query = crate::shape::envelope_of(bounds, margin);
            for neighbour in tree.locate_in_envelope_intersecting(query) {
                let Some(neighbour_bounds) = bounds_of_item(neighbour) else {
                    continue;
                };
                if box_distance(bounds, neighbour_bounds) >= limit_nm {
                    continue;
                }
                if exposed.is_some_and(|item| {
                    std::ptr::eq(item.layer, neighbour.layer)
                        && std::ptr::eq(item.object, neighbour.object)
                }) {
                    continue;
                }
                // The ring does not depend on the neighbour: built once above.
                let Some((gap, from, to)) =
                    crate::shape::rings_pair_to_item(&opening, object, neighbour, limit_nm)
                else {
                    continue;
                };
                // Touching is the exposed pad or a deliberate connection.
                if gap <= 0 || !below_minimum(gap, limit_nm) {
                    continue;
                }
                if let Some(connectivity) = connectivity {
                    let exposed_item = exposed;
                    let same_group = exposed_item.is_some_and(|item| {
                        connectivity.same_group(
                            item.layer_index,
                            item.index,
                            neighbour.layer_index,
                            neighbour.index,
                        )
                    });
                    let exposed_state =
                        exposed_item.map(|item| connectivity.state(item.layer_index, item.index));
                    let neighbour_state =
                        connectivity.state(neighbour.layer_index, neighbour.index);
                    let same_net = matches!(
                        (exposed_state, neighbour_state),
                        (Some(NetState::One(left)), NetState::One(right)) if left == right
                    );
                    let rounding_without_proof = gap
                        <= crate::connectivity::CONNECTIVITY_TOLERANCE_NM
                        && (!matches!(exposed_state, Some(NetState::One(_)))
                            || !matches!(neighbour_state, NetState::One(_)));
                    if same_group || same_net || rounding_without_proof {
                        continue;
                    }
                }
                neighbours.insert((neighbour.layer.name.clone(), neighbour.index));
                let position = [from.x.get(), from.y.get()];
                sites.push(Site {
                    position_nm: position,
                    measured_nm: gap,
                    a_nm: Some(position),
                    b_nm: Some([to.x.get(), to.y.get()]),
                });
                if closest.is_none_or(|(current, _)| gap < current) {
                    closest = Some((gap, position));
                }
            }
        }
        if let Some((gap, position)) = closest {
            sites.sort_by_key(|site| site.measured_nm);
            findings.push(Finding {
                rule: "mask.copper".to_owned(),
                severity: Severity::Warning,
                count: neighbours.len(),
                layer: layer.name.clone(),
                layer_index: Some(layer_index),
                measured_nm: gap,
                limit_nm,
                position_nm: position,
                message: "copper is close to a solder-mask opening".to_owned(),
                sites,
            });
        }
    }
}
