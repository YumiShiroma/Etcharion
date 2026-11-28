//! copper rules.

use crate::*;

pub(crate) fn check_trace_width(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        for object in &layer.objects {
            if !matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
                continue;
            }
            if object.width.get() == 0 || !below_minimum(object.width.get(), profile.trace_width_nm)
            {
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
                layer_index: Some(layer_index),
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
    connectivity: Option<&Connectivity>,
    findings: &mut Vec<Finding>,
) {
    let profile_limit_nm = profile.spacing_nm;
    if profile_limit_nm <= 0 && profile.voltage_v <= 0.0 && board.net_voltages.is_empty() {
        return;
    }

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        // Mask exposure only matters when a voltage is set; without one the
        // profile's single spacing limit is used and no mask index is built.
        let exposed = if profile.voltage_v > 0.0 || !board.net_voltages.is_empty() {
            exposed_objects(board, layer)
        } else {
            Vec::new()
        };
        let query_limit_nm = layer_query_limit_nm(board, profile, layer_index, layer, &exposed);
        let limit = Nm::new(query_limit_nm).to_mm();
        check_layer_spacing(
            board,
            layer,
            layer_index,
            &exposed,
            profile,
            profile_limit_nm,
            nets,
            connectivity,
            limit,
            findings,
        );
    }
}

/// Every pad and trace pair on one copper layer, against the pair's own limit.
#[allow(clippy::too_many_arguments)]
fn check_layer_spacing(
    board: &Board,
    layer: &etcharion_model::Layer,
    layer_index: usize,
    exposed: &[bool],
    profile: &Profile,
    profile_limit_nm: i64,
    nets: Option<&NetMap>,
    connectivity: Option<&Connectivity>,
    limit: f64,
    findings: &mut Vec<Finding>,
) {
    use rstar::RTree;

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
        return;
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
            let (limit_nm, condition, governs, volts) = pair_limit_nm(
                board,
                profile,
                layer_index,
                layer,
                exposed,
                index,
                other.object as usize,
            );
            if limit_nm <= 0 {
                continue;
            }
            let Some((gap, from, to)) =
                spacing_pair(layer, object, other.object as usize, limit_nm)
            else {
                continue;
            };
            if !clearance_between(
                connectivity,
                nets,
                layer_index,
                index,
                other.object as usize,
            ) {
                continue;
            }
            let position = [from.x.get(), from.y.get()];
            findings.push(Finding {
                rule: "copper.spacing".to_owned(),
                severity: Severity::Error,
                count: 1,
                layer: layer.name.clone(),
                layer_index: Some(layer_index),
                measured_nm: gap,
                limit_nm,
                position_nm: position,
                message: spacing_message(
                    limit_nm,
                    condition,
                    &volts,
                    governs,
                    profile_limit_nm,
                    "a neighbour",
                ),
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

/// Whether two separate copper groups are two nets that deserve a clearance.
///
/// Same group is one conductor: a pad on its own trace, a trace in its zone.
/// Same extracted net on two groups is still one net, and a group that already
/// carries several nets has its own short finding, so neither is a clearance.
/// Unknown copper cannot prove it is the same net, so a positive gap stays a
/// clearance until the extractor attributes it.
pub(crate) fn clearance_between(
    connectivity: Option<&Connectivity>,
    nets: Option<&NetMap>,
    layer_index: usize,
    left: usize,
    right: usize,
) -> bool {
    if let Some(connectivity) = connectivity {
        if connectivity.same_group(layer_index, left, layer_index, right) {
            return false;
        }
        match (
            connectivity.state(layer_index, left),
            connectivity.state(layer_index, right),
        ) {
            (NetState::Short, _) | (_, NetState::Short) => return false,
            (NetState::One(left), NetState::One(right)) => return left != right,
            _ => {}
        }
    }
    if let Some(nets) = nets
        && let (Some(left), Some(right)) = (
            nets.get(&(layer_index, left)),
            nets.get(&(layer_index, right)),
        )
        && left == right
    {
        return false;
    }
    true
}

/// Reports each conductor that carries more than one net once, as a short.
///
/// A group is a connected piece of copper: three pads of one net joined to a
/// trace of another is still one short, not three clearance pairs. Only an
/// imported net can prove a short: the extractor numbers centre-line groups, so
/// a pad and its trace or a pour and the fragments inside it can carry several
/// numbers while being one conductor. Extracted junctions therefore become one
/// info row that says how many there were and why they are not errors. A group
/// with no net at all is unattributed copper; it cannot prove a short either,
/// so it is one info line telling the user the extraction was incomplete.
pub(crate) fn check_copper_shorts(
    board: &Board,
    connectivity: &Connectivity,
    source: NetSource,
    findings: &mut Vec<Finding>,
) {
    let mut junctions: Vec<[i64; 2]> = Vec::new();
    for (layer_index, groups) in connectivity.layers() {
        let Some(layer) = board.layers.get(*layer_index) else {
            continue;
        };
        for group in groups.groups() {
            match group.state() {
                NetState::Short if source == NetSource::Imported => {
                    let names = group
                        .nets
                        .iter()
                        .map(|net| connectivity.label(*layer_index, *net))
                        .collect::<Vec<_>>();
                    let message = match names.as_slice() {
                        [left, right] => format!("short between nets {left} and {right}"),
                        _ => format!("short between nets {}", names.join(", ")),
                    };
                    findings.push(Finding {
                        rule: "copper.short".to_owned(),
                        severity: Severity::Error,
                        count: 1,
                        layer: layer.name.clone(),
                        layer_index: Some(*layer_index),
                        measured_nm: 0,
                        limit_nm: 0,
                        position_nm: group.point,
                        message,
                        sites: Vec::new(),
                    });
                }
                NetState::Short => junctions.push(group.point),
                // An imported file may name nothing at all, or only part of its
                // copper. Every unnamed conductor is reported, even a lone
                // pad, so a mixed file says how much stayed unattributed. The
                // extractor's own leftovers stay one line per group to keep the
                // approximation note quiet.
                NetState::Unknown if source == NetSource::Imported || group.objects.len() > 1 => {
                    let message = if source == NetSource::Imported {
                        format!(
                            "{} copper objects are unnamed by the file; they stay unattributed",
                            group.objects.len()
                        )
                    } else {
                        format!(
                            "{} copper objects have no extracted net; connectivity is incomplete",
                            group.objects.len()
                        )
                    };
                    findings.push(Finding {
                        rule: "copper.unattributed".to_owned(),
                        severity: Severity::Info,
                        count: group.objects.len(),
                        layer: layer.name.clone(),
                        layer_index: Some(*layer_index),
                        measured_nm: 0,
                        limit_nm: 0,
                        position_nm: group.point,
                        message,
                        sites: Vec::new(),
                    });
                }
                _ => {}
            }
        }
    }
    if source == NetSource::Extracted && !junctions.is_empty() {
        let count = junctions.len();
        findings.push(Finding {
            rule: "copper.junctions".to_owned(),
            severity: Severity::Info,
            count,
            layer: String::new(),
            layer_index: None,
            measured_nm: 0,
            limit_nm: 0,
            position_nm: junctions[0],
            message: format!(
                "{count} junction{} where the extracted net numbers disagree; extraction is approximate, connect a netlist for short checking",
                if count == 1 { "" } else { "s" }
            ),
            sites: junctions
                .into_iter()
                .map(|position| Site {
                    position_nm: position,
                    measured_nm: 0,
                    a_nm: None,
                    b_nm: None,
                })
                .collect(),
        });
    }
}

/// The gap between two objects, with the pair of points that achieved it.
/// One solder-mask opening's box, for the exposure query.
struct MaskOpening {
    envelope: rstar::AABB<[f64; 2]>,
}

impl rstar::RTreeObject for MaskOpening {
    type Envelope = rstar::AABB<[f64; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.envelope
    }
}

/// Whether a copper layer is an inner layer, for the IPC-2221B column.
fn is_inner(layer: &etcharion_model::Layer) -> bool {
    layer.side == LayerSide::Inner
}

/// Which copper objects an outer mask opening exposes, by object index.
///
/// The model has no per-gap coating statement: an opening's outline is known,
/// but whether the web between two openings really covers the copper between
/// them depends on the web width and the mask registration. A copper object
/// whose box intersects an opening is therefore treated as exposed, and any
/// pair that involves one is measured with the uncoated `B2` column. That is
/// the conservative column: `B2` is never smaller than `B4`. An outer layer
/// with no solder-mask layer at all is bare copper and every object is exposed.
fn exposed_objects(board: &Board, layer: &etcharion_model::Layer) -> Vec<bool> {
    let length = layer.objects.len();
    if is_inner(layer) {
        return vec![false; length];
    }
    let mut openings = Vec::new();
    let mut has_mask = false;
    for mask in &board.layers {
        if mask.kind() != LayerKind::SolderMask || mask.side != layer.side {
            continue;
        }
        has_mask = true;
        for object in &mask.objects {
            // A clear object is a hole in the film, not an opening.
            if object.clear {
                continue;
            }
            let Some(bounds) = mask.object_bounds_geometry(object) else {
                continue;
            };
            openings.push(MaskOpening {
                envelope: rstar::AABB::from_corners(
                    [bounds.min().x.to_mm(), bounds.min().y.to_mm()],
                    [bounds.max().x.to_mm(), bounds.max().y.to_mm()],
                ),
            });
        }
    }
    if !has_mask {
        return vec![true; length];
    }
    if openings.is_empty() {
        return vec![false; length];
    }
    let tree = rstar::RTree::bulk_load(openings);
    layer
        .objects
        .iter()
        .map(|object| {
            let Some(bounds) = layer.object_bounds_geometry(object) else {
                return false;
            };
            let query = rstar::AABB::from_corners(
                [bounds.min().x.to_mm(), bounds.min().y.to_mm()],
                [bounds.max().x.to_mm(), bounds.max().y.to_mm()],
            );
            tree.locate_in_envelope_intersecting(query).next().is_some()
        })
        .collect()
}

/// The coating column a pair belongs to, from its layer and mask exposure.
fn pair_condition(
    profile: &Profile,
    layer: &etcharion_model::Layer,
    exposed: &[bool],
    left: usize,
    right: usize,
) -> ConductorCondition {
    if is_inner(layer) {
        return ConductorCondition::B1;
    }
    // A profile that declares bare external copper is believed even where the
    // mask would otherwise cover the pair.
    if profile.conductor_condition == ConductorCondition::B2
        || exposed.get(left).copied().unwrap_or(false)
        || exposed.get(right).copied().unwrap_or(false)
    {
        return ConductorCondition::B2;
    }
    ConductorCondition::B4
}

/// The limit a pair is measured against, and whether the IPC column set it.
fn pair_limit_nm<'a>(
    board: &'a Board,
    profile: &Profile,
    layer_index: usize,
    layer: &etcharion_model::Layer,
    exposed: &[bool],
    left: usize,
    right: usize,
) -> (i64, ConductorCondition, bool, PairVolts<'a>) {
    let condition = pair_condition(profile, layer, exposed, left, right);
    let volts = pair_volts(board, profile, layer_index, left, right);
    let ipc = crate::ipc::spacing_limit_nm(volts.volts, condition);
    if ipc > profile.spacing_nm {
        (ipc, condition, true, volts)
    } else {
        (profile.spacing_nm, condition, false, volts)
    }
}

/// The widest limit any pair on this layer can have, for the tree query.
fn layer_query_limit_nm(
    board: &Board,
    profile: &Profile,
    layer_index: usize,
    layer: &etcharion_model::Layer,
    exposed: &[bool],
) -> i64 {
    let condition = if is_inner(layer) {
        ConductorCondition::B1
    } else if profile.conductor_condition == ConductorCondition::B2
        || exposed.iter().any(|value| *value)
    {
        ConductorCondition::B2
    } else {
        ConductorCondition::B4
    };
    let voltage = layer_net_voltage(board, layer_index, layer).max(profile.voltage_v);
    profile
        .spacing_nm
        .max(crate::ipc::spacing_limit_nm(voltage, condition))
}

/// Names the column and the value that applied when IPC-2221B governs a pair.
fn spacing_message(
    limit_nm: i64,
    condition: ConductorCondition,
    volts: &PairVolts<'_>,
    governs: bool,
    profile_limit_nm: i64,
    target: &str,
) -> String {
    let pair = volts
        .describe()
        .map(|pair| format!(" ({pair})"))
        .unwrap_or_default();
    if !governs {
        return format!("copper is closer to {target} than the profile allows{pair}");
    }
    let why = match condition {
        ConductorCondition::B1 => "internal",
        ConductorCondition::B2 => "external uncoated; the mask does not provably cover the gap",
        ConductorCondition::B4 => "external coated",
    };
    format!(
        "copper is closer to {target} than the profile allows; {} requires {:.3} mm ({:?}, {:.3} V, {why}), profile {:.3} mm{pair}",
        crate::ipc::IPC_2221,
        Nm::new(limit_nm).to_mm(),
        condition,
        volts.volts,
        Nm::new(profile_limit_nm).to_mm()
    )
}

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
    // Touching objects are a connection, not a clearance problem, and a gap
    // within the rounding allowance meets the limit.
    (gap > 0 && below_minimum(gap, limit_nm)).then_some((gap, from, to))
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
    connectivity: Option<&Connectivity>,
    findings: &mut Vec<Finding>,
) {
    let profile_limit_nm = profile.spacing_nm;
    if profile_limit_nm <= 0 && profile.voltage_v <= 0.0 && board.net_voltages.is_empty() {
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
        let exposed = if profile.voltage_v > 0.0 || !board.net_voltages.is_empty() {
            exposed_objects(board, layer)
        } else {
            Vec::new()
        };
        let limit_nm = layer_query_limit_nm(board, profile, layer_index, layer, &exposed);
        let check = PourSpacing {
            board,
            layer,
            layer_index,
            nets,
            connectivity,
            profile,
            profile_limit_nm,
            exposed: &exposed,
            limit: Nm::new(limit_nm).to_mm(),
        };
        check.against_copper(&tree, findings);
        check.between_pours(&tree, findings);
    }
}

/// One layer's pour spacing, with the limit and connectivity it is judged against.
struct PourSpacing<'a> {
    board: &'a Board,
    layer: &'a etcharion_model::Layer,
    layer_index: usize,
    nets: Option<&'a NetMap>,
    connectivity: Option<&'a Connectivity>,
    profile: &'a Profile,
    profile_limit_nm: i64,
    exposed: &'a [bool],
    limit: f64,
}

impl PourSpacing<'_> {
    /// The limit for one pair, with the IPC column when it governs.
    fn pair_limit_nm(
        &self,
        left: usize,
        right: usize,
    ) -> (i64, ConductorCondition, bool, PairVolts<'_>) {
        pair_limit_nm(
            self.board,
            self.profile,
            self.layer_index,
            self.layer,
            self.exposed,
            left,
            right,
        )
    }

    /// One finding, with the layer and limit this check carries.
    fn finding(&self, gap: i64, limit_nm: i64, message: String, position_nm: [i64; 2]) -> Finding {
        Finding {
            rule: "copper.pour_spacing".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: self.layer.name.clone(),
            layer_index: Some(self.layer_index),
            measured_nm: gap,
            limit_nm,
            position_nm,
            message,
            sites: Vec::new(),
        }
    }

    /// Pads and traces against every pour boundary.
    ///
    /// A zero gap is connectivity: the same conductor, or a short that the
    /// group pass reports once for the whole piece of metal. This rule only
    /// measures a positive gap between two groups that are not the same net.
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

            for segment in tree.locate_in_envelope_intersecting(query) {
                let pour = segment.object as usize;
                if pour == index {
                    continue;
                }
                let (best, on_copper, on_pour) = closest_to_segment(&ring, segment);
                let gap = (best - reach).max(0);
                let (limit_nm, condition, governs, volts) = self.pair_limit_nm(index, pour);
                if limit_nm <= 0 || gap == 0 || !below_minimum(gap, limit_nm) {
                    continue;
                }
                if !clearance_between(self.connectivity, self.nets, self.layer_index, index, pour) {
                    continue;
                }
                // Point at the copper edge, not at the object's first vertex.
                let position = copper_edge(on_copper, on_pour, reach, best);
                findings.push(self.finding(
                    gap,
                    limit_nm,
                    spacing_message(
                        limit_nm,
                        condition,
                        &volts,
                        governs,
                        self.profile_limit_nm,
                        "a pour",
                    ),
                    position,
                ));
                break;
            }
        }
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
                let gap = segment_distance(segment.a, segment.b, other.a, other.b);
                let (limit_nm, condition, governs, volts) =
                    self.pair_limit_nm(segment.object as usize, other.object as usize);
                if limit_nm <= 0 || gap == 0 || !below_minimum(gap, limit_nm) {
                    continue;
                }
                if !clearance_between(
                    self.connectivity,
                    self.nets,
                    self.layer_index,
                    segment.object as usize,
                    other.object as usize,
                ) {
                    continue;
                }
                reported.insert(pair);
                findings.push(self.finding(
                    gap,
                    limit_nm,
                    spacing_message(
                        limit_nm,
                        condition,
                        &volts,
                        governs,
                        self.profile_limit_nm,
                        "pours",
                    ),
                    [
                        (segment.a.x.get() + segment.b.x.get()) / 2,
                        (segment.a.y.get() + segment.b.y.get()) / 2,
                    ],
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

    for (layer_index, layer) in board.layers.iter().enumerate() {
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
            if !below_minimum(distance, limit_nm) {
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
                layer_index: Some(layer_index),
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
