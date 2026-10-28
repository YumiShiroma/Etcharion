//! mask rules.

use crate::*;

/// Minimum mask opening beyond the copper pad it exposes.
///
/// A mask opening and its pad share a centre in the formats read here. A mask
/// opening with no copper under it is intentional (a test point, a fiducial)
/// and is skipped.
pub(crate) fn check_mask_expansion(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    if profile.mask_expansion_nm <= 0 {
        return;
    }
    let mut pads: BTreeMap<(u8, i64, i64), i64> = BTreeMap::new();
    for layer in &board.layers {
        if layer.kind != LayerKind::Copper {
            continue;
        }
        for object in &layer.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                continue;
            };
            let Some(radius) = pad_radius(&aperture.shape) else {
                continue;
            };
            pads.entry((side_key(layer.side), point.x.get(), point.y.get()))
                .and_modify(|current| *current = (*current).max(radius))
                .or_insert(radius);
        }
    }

    for layer in &board.layers {
        if layer.kind != LayerKind::SolderMask {
            continue;
        }
        for object in &layer.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            let Some(aperture) = layer.apertures.get(&object.aperture) else {
                continue;
            };
            let Some(mask_radius) = pad_radius(&aperture.shape) else {
                continue;
            };
            let Some(pad_radius) = pads.get(&(side_key(layer.side), point.x.get(), point.y.get()))
            else {
                continue;
            };
            let expansion = mask_radius - pad_radius;
            if expansion >= profile.mask_expansion_nm {
                continue;
            }
            findings.push(Finding {
                rule: "mask.expansion".to_owned(),
                severity: Severity::Warning,
                layer: layer.name.clone(),
                measured_nm: expansion.max(0),
                limit_nm: profile.mask_expansion_nm,
                position_nm: [point.x.get(), point.y.get()],
                message: "solder-mask opening is too close to the pad".to_owned(),
            });
        }
    }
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
                if gap >= limit_nm {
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
