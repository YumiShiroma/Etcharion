//! silkscreen rules.

use crate::*;

/// Thin silkscreen strokes are not printed reliably.
pub(crate) fn check_silkscreen_width(
    board: &Board,
    profile: &Profile,
    findings: &mut Vec<Finding>,
) {
    if profile.silkscreen_width_nm <= 0 {
        return;
    }
    for layer in &board.layers {
        if layer.kind != LayerKind::Silkscreen {
            continue;
        }
        for object in &layer.objects {
            if !matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
                continue;
            }
            if object.width.get() >= profile.silkscreen_width_nm {
                continue;
            }
            let Some(point) = layer.object_points(object).first() else {
                continue;
            };
            findings.push(Finding {
                rule: "silkscreen.min_width".to_owned(),
                severity: Severity::Warning,
                count: 1,
                layer: layer.name.clone(),
                measured_nm: object.width.get(),
                limit_nm: profile.silkscreen_width_nm,
                position_nm: [point.x.get(), point.y.get()],
                message: "silkscreen stroke is thinner than the profile allows".to_owned(),
            });
        }
    }
}

/// Silkscreen must not touch exposed copper.
///
/// Mask openings are indexed by box and queried with the silkscreen box, then
/// the exact outline distance decides. A silkscreen object is reported once,
/// at its first point.
pub(crate) fn check_silkscreen_over_pad(
    board: &Board,
    profile: &Profile,
    findings: &mut Vec<Finding>,
) {
    use rstar::{RTree, RTreeObject};

    struct Opening {
        envelope: rstar::AABB<[f64; 2]>,
        ring: Vec<Point>,
    }
    impl RTreeObject for Opening {
        type Envelope = rstar::AABB<[f64; 2]>;
        fn envelope(&self) -> Self::Envelope {
            self.envelope
        }
    }

    let mut openings: BTreeMap<u8, Vec<Opening>> = BTreeMap::new();
    for layer in &board.layers {
        if layer.kind != LayerKind::SolderMask {
            continue;
        }
        for object in &layer.objects {
            let ring = object_ring(layer, object);
            if ring.len() < 2 {
                continue;
            }
            let Some(bounds) = bounds_of(&ring) else {
                continue;
            };
            openings
                .entry(side_key(layer.side))
                .or_default()
                .push(Opening {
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
                    ring,
                });
        }
    }
    if openings.is_empty() {
        return;
    }
    let trees = openings
        .into_iter()
        .map(|(side, list)| (side, RTree::bulk_load(list)))
        .collect::<BTreeMap<_, _>>();

    let clearance = profile.silkscreen_clearance_nm;
    for layer in &board.layers {
        if layer.kind != LayerKind::Silkscreen {
            continue;
        }
        let Some(tree) = trees.get(&side_key(layer.side)) else {
            continue;
        };
        for object in &layer.objects {
            let ring = object_ring(layer, object);
            if ring.len() < 2 {
                continue;
            }
            let Some(bounds) = bounds_of(&ring) else {
                continue;
            };
            let delta = clearance as f64 / 1e6;
            let query = rstar::AABB::from_corners(
                [
                    bounds.min().x.get() as f64 / 1e6 - delta,
                    bounds.min().y.get() as f64 / 1e6 - delta,
                ],
                [
                    bounds.max().x.get() as f64 / 1e6 + delta,
                    bounds.max().y.get() as f64 / 1e6 + delta,
                ],
            );
            // The reported measurement is the closest gap found, not the
            // limit: "touching" and "0.14 mm away" are different problems.
            let mut closest: Option<i64> = None;
            for opening in tree.locate_in_envelope_intersecting(query) {
                let gap = if ring_inside(&ring, &opening.ring) {
                    Some(0)
                } else {
                    ring_distance_between(&ring, &opening.ring)
                };
                let Some(gap) = gap else {
                    continue;
                };
                if gap >= clearance {
                    continue;
                }
                if closest.is_none_or(|current| gap < current) {
                    closest = Some(gap);
                }
            }
            let Some(gap) = closest else {
                continue;
            };
            let Some(point) = ring.first() else {
                continue;
            };
            findings.push(Finding {
                rule: "silkscreen.pad_clearance".to_owned(),
                severity: Severity::Warning,
                count: 1,
                layer: layer.name.clone(),
                measured_nm: gap,
                limit_nm: clearance,
                position_nm: [point.x.get(), point.y.get()],
                message: "silkscreen touches a mask opening".to_owned(),
            });
        }
    }
}
