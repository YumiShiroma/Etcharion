//! copper rules.

use crate::*;

pub(crate) fn check_trace_width(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    for layer in &board.layers {
        if layer.kind() != LayerKind::Copper {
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
                count: 1,
                layer: layer.name.clone(),
                measured_nm: object.width.get(),
                limit_nm: profile.trace_width_nm,
                position_nm: [point.x.get(), point.y.get()],
                message: "trace is narrower than the profile minimum".to_owned(),
                sites: Vec::new(),
            });
        }
    }
}

/// Reports copper closer than the profile spacing allows.
///
/// Pads and traces are compared pairwise. Pours are handled separately: their
/// bounding boxes cover the layer, so a box query cannot narrow anything; the
/// next pass queries their boundary segments instead.
pub(crate) fn check_spacing(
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
    let limit = Nm::new(limit_nm).to_mm();

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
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
                if let Some(nets) = nets {
                    let left = nets.get(&(layer_index, index));
                    let right = nets.get(&(layer_index, other.object as usize));
                    if let (Some(left), Some(right)) = (left, right)
                        && left == right
                    {
                        continue;
                    }
                }
                let Some((gap, from, to)) =
                    spacing_pair(layer, object, other.object as usize, limit_nm)
                else {
                    continue;
                };
                let position = [from.x.get(), from.y.get()];
                findings.push(Finding {
                    rule: "copper.spacing".to_owned(),
                    severity: Severity::Error,
                    count: 1,
                    layer: layer.name.clone(),
                    measured_nm: gap,
                    limit_nm,
                    position_nm: position,
                    message: "copper is closer to a neighbour than the profile allows".to_owned(),
                    sites: vec![Site {
                        position_nm: position,
                        measured_nm: gap,
                        a_nm: Some(position),
                        b_nm: Some([to.x.get(), to.y.get()]),
                    }],
                });
            }
        }
    }
}

/// The gap between two objects, with the pair of points that achieved it.
fn spacing_pair(
    layer: &etcharion_model::Layer,
    object: &etcharion_model::GraphicObject,
    other: usize,
    limit_nm: i64,
) -> Option<(i64, Point, Point)> {
    let neighbour = layer.objects.get(other)?;
    let (Some(bounds), Some(neighbour_bounds)) = (
        layer.object_bounds_geometry(object),
        layer.object_bounds_geometry(neighbour),
    ) else {
        return None;
    };
    if box_distance(bounds, neighbour_bounds) >= limit_nm {
        return None;
    }
    let (gap, from, to) = crate::shape::shape_pair((layer, object), (layer, neighbour))?;
    // Touching objects are a connection, not a clearance problem.
    (gap > 0 && gap < limit_nm).then_some((gap, from, to))
}

/// Every boundary segment of every pour on the layer, indexed for a box query.
fn pour_segments(layer: &etcharion_model::Layer) -> Vec<PourSegment> {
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
                            Nm::new(a.x.get().min(b.x.get())).to_mm(),
                            Nm::new(a.y.get().min(b.y.get())).to_mm(),
                        ],
                        [
                            Nm::new(a.x.get().max(b.x.get())).to_mm(),
                            Nm::new(a.y.get().max(b.y.get())).to_mm(),
                        ],
                    ),
                    a,
                    b,
                    object: object_index as u32,
                });
            }
        }
    }
    segments
}

/// Clearance between a pour boundary and pads, traces or another pour.
///
/// Only boundaries are indexed, including holes: a trace inside a pour hole is
/// near the hole ring, which is exactly where the rule should look.
pub(crate) fn check_region_spacing(
    board: &Board,
    profile: &Profile,
    nets: Option<&NetMap>,
    findings: &mut Vec<Finding>,
) {
    let limit_nm = profile.spacing_nm;
    if limit_nm <= 0 {
        return;
    }
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        let segments = pour_segments(layer);
        if segments.is_empty() {
            continue;
        }
        let tree = rstar::RTree::bulk_load(segments);
        let check = PourSpacing {
            layer,
            layer_index,
            nets,
            limit_nm,
            limit: Nm::new(limit_nm).to_mm(),
        };
        check.against_copper(&tree, findings);
        check.between_pours(&tree, findings);
    }
}

/// One layer's pour spacing, with the limit and net map it is judged against.
struct PourSpacing<'a> {
    layer: &'a etcharion_model::Layer,
    layer_index: usize,
    nets: Option<&'a NetMap>,
    limit_nm: i64,
    limit: f64,
}

impl PourSpacing<'_> {
    /// Copper on the same net is not a clearance problem.
    fn same_net(&self, left: usize, right: usize) -> bool {
        match (self.net_of(left), self.net_of(right)) {
            (Some(left), Some(right)) => left == right,
            _ => false,
        }
    }

    /// One finding, with the layer and limit this check carries.
    fn finding(&self, measured_nm: i64, position_nm: [i64; 2], message: &str) -> Finding {
        Finding {
            rule: "copper.pour_spacing".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: self.layer.name.clone(),
            measured_nm,
            limit_nm: self.limit_nm,
            position_nm,
            message: message.to_owned(),
            sites: Vec::new(),
        }
    }

    /// Pads and traces against every pour boundary.
    ///
    /// A zero gap has two meanings: two nets touching (a short) and one shape
    /// continuing into the other (a connection). The net map decides, but only
    /// when both objects carry a net. An object the extractor left without one
    /// is copper the pour already owns: a pad on the pour's own boundary, for
    /// example, which the connectivity pass could not attribute because the
    /// touch happens on an edge it did not index. Calling that a short would
    /// invent a second net that does not exist, so an unattributed touch is
    /// skipped; a pair of known, different nets at zero is reported.
    fn against_copper(&self, tree: &rstar::RTree<PourSegment>, findings: &mut Vec<Finding>) {
        for (index, object) in self.layer.objects.iter().enumerate() {
            if !matches!(
                object.kind,
                ObjectKind::Trace | ObjectKind::Arc | ObjectKind::Flash
            ) {
                continue;
            }
            let ring = object_ring(self.layer, object);
            if ring.is_empty() {
                continue;
            }
            let Some(bounds) = self.layer.object_bounds_geometry(object) else {
                continue;
            };
            let query = rstar::AABB::from_corners(
                [
                    bounds.min().x.to_mm() - self.limit,
                    bounds.min().y.to_mm() - self.limit,
                ],
                [
                    bounds.max().x.to_mm() + self.limit,
                    bounds.max().y.to_mm() + self.limit,
                ],
            );
            let reach = object.width.get() / 2;
            let own_net = self.net_of(index);

            for segment in tree.locate_in_envelope_intersecting(query) {
                let pour = segment.object as usize;
                if pour == index {
                    continue;
                }
                let pour_net = self.net_of(pour);
                if own_net.is_some() && own_net == pour_net {
                    continue;
                }
                let (best, on_copper, on_pour) = closest_to_segment(&ring, segment);
                let gap = (best - reach).max(0);
                if gap >= self.limit_nm {
                    continue;
                }
                if gap == 0 && (own_net.is_none() || pour_net.is_none()) {
                    continue;
                }
                // Point at the copper edge, not at the object's first vertex: a
                // short is only explainable where the two outlines meet.
                let position = copper_edge(on_copper, on_pour, reach, best);
                let message = if gap == 0 {
                    "copper touches a pour of another net (short)"
                } else {
                    "copper is closer to a pour than the profile allows"
                };
                findings.push(self.finding(gap, position, message));
                break;
            }
        }
    }

    /// Net of one object on this layer, when the caller supplied connectivity.
    fn net_of(&self, index: usize) -> Option<u32> {
        self.nets
            .and_then(|nets| nets.get(&(self.layer_index, index)).copied())
    }

    /// Pour against pour: one finding per pair of region objects.
    fn between_pours(&self, tree: &rstar::RTree<PourSegment>, findings: &mut Vec<Finding>) {
        let mut reported = BTreeSet::new();
        for segment in tree.iter() {
            let query = rstar::AABB::from_corners(
                [
                    Nm::new(segment.a.x.get().min(segment.b.x.get())).to_mm() - self.limit,
                    Nm::new(segment.a.y.get().min(segment.b.y.get())).to_mm() - self.limit,
                ],
                [
                    Nm::new(segment.a.x.get().max(segment.b.x.get())).to_mm() + self.limit,
                    Nm::new(segment.a.y.get().max(segment.b.y.get())).to_mm() + self.limit,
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
                if self.same_net(segment.object as usize, other.object as usize) {
                    continue;
                }
                let gap = segment_distance(segment.a, segment.b, other.a, other.b);
                if gap >= self.limit_nm {
                    continue;
                }
                reported.insert(pair);
                findings.push(self.finding(
                    gap,
                    [
                        (segment.a.x.get() + segment.b.x.get()) / 2,
                        (segment.a.y.get() + segment.b.y.get()) / 2,
                    ],
                    "pours are closer than the profile allows",
                ));
            }
        }
    }
}

/// The closest pair between a ring and one indexed pour segment.
///
/// The returned points are ordered: the first is on the copper being measured,
/// the second on the pour.
fn closest_to_segment(ring: &[Point], segment: &PourSegment) -> (i64, Point, Point) {
    let mut best = (i64::MAX, Point::ORIGIN, Point::ORIGIN);
    for (c, d) in ring_segments(ring) {
        for endpoint in [segment.a, segment.b] {
            let (distance, on_copper) = point_segment_closest(endpoint, c, d);
            if distance < best.0 {
                best = (distance, on_copper, endpoint);
            }
        }
        for endpoint in [c, d] {
            let (distance, on_pour) = point_segment_closest(endpoint, segment.a, segment.b);
            if distance < best.0 {
                best = (distance, endpoint, on_pour);
            }
        }
    }
    best
}

/// The copper edge nearest the pour, moving a stroked centreline out by `reach`.
///
/// A finding must point at the metal, not at the middle of a trace. When the
/// stroke already covers the distance, the edge stops on the pour point.
fn copper_edge(point: Point, other: Point, reach: i64, distance: i64) -> [i64; 2] {
    let origin = [point.x.get(), point.y.get()];
    if reach <= 0 || distance <= 0 {
        return origin;
    }
    let dx = (other.x.get() - point.x.get()) as f64;
    let dy = (other.y.get() - point.y.get()) as f64;
    let length = dx.hypot(dy);
    if length <= f64::EPSILON {
        return origin;
    }
    let step = (reach as f64).min(length);
    [
        (point.x.get() as f64 + dx / length * step).round() as i64,
        (point.y.get() as f64 + dy / length * step).round() as i64,
    ]
}

/// Approximates copper-to-edge with bounding boxes.
///
/// A real clearance needs ring-to-ring distance, which arrives with the
/// clearance rule; a box test is deliberately conservative and cheap.
pub(crate) fn check_copper_to_edge(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    // A scored job needs more material beside the cut than a routed one. The
    // panelizer writes a `V-Cut` layer when it scores the array, and that layer
    // is the only signal the canonical board carries: no format this build reads
    // stores a V-cut specification. Without the layer the routed limit applies.
    let scored = board.layers.iter().any(is_scored_mark);
    let (limit_nm, rule, field) = if scored && profile.scored_edge_clearance_nm > 0 {
        (
            profile.scored_edge_clearance_nm,
            "copper.scored_edge",
            "scored_edge_clearance_nm",
        )
    } else {
        (
            profile.copper_to_edge_nm,
            "copper.copper_to_edge",
            "copper_to_edge_nm",
        )
    };
    if limit_nm <= 0 {
        return;
    }
    // A panel carries one outline per instance, so the board edge is the union
    // of them, not the first one found.
    let Some(outline) = board
        .layers
        .iter()
        .filter(|layer| layer.kind() == LayerKind::Outline)
        .filter_map(|layer| layer.bounds())
        .reduce(|left, right| left.union(&right))
    else {
        return;
    };

    for layer in &board.layers {
        if layer.kind() != LayerKind::Copper {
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
            let Some((side, distance)) = inset
                .iter()
                .copied()
                .enumerate()
                .min_by_key(|(_, distance)| *distance)
            else {
                continue;
            };
            if distance >= limit_nm {
                continue;
            }
            // The pair from the copper to the edge it is closest to, so the
            // checklist can draw the gap and label it.
            let centre = bounds.centre();
            let (from, to) = match side {
                0 => (
                    Point::new(bounds.min().x, centre.y),
                    Point::new(outline.min().x, centre.y),
                ),
                1 => (
                    Point::new(centre.x, bounds.min().y),
                    Point::new(centre.x, outline.min().y),
                ),
                2 => (
                    Point::new(bounds.max().x, centre.y),
                    Point::new(outline.max().x, centre.y),
                ),
                _ => (
                    Point::new(centre.x, bounds.max().y),
                    Point::new(centre.x, outline.max().y),
                ),
            };
            let position = [from.x.get(), from.y.get()];
            findings.push(Finding {
                rule: rule.to_owned(),
                severity: Severity::Error,
                count: 1,
                layer: layer.name.clone(),
                measured_nm: distance,
                limit_nm,
                position_nm: position,
                message: format!(
                    "copper is {} mm from the {} board edge; the profile requires {} mm ({})",
                    mm(distance),
                    if scored { "scored" } else { "routed" },
                    mm(limit_nm),
                    profile.source_text(field)
                ),
                sites: vec![Site {
                    position_nm: position,
                    measured_nm: distance,
                    a_nm: Some(position),
                    b_nm: Some([to.x.get(), to.y.get()]),
                }],
            });
        }
    }
}

/// Whether a layer marks a scored edge.
///
/// The panelizer writes `V-Cut` for a scored array; a layer with that name is
/// the convention the two crates share today.
fn is_scored_mark(layer: &etcharion_model::Layer) -> bool {
    layer.name.eq_ignore_ascii_case("v-cut") || layer.name.eq_ignore_ascii_case("vcut")
}
