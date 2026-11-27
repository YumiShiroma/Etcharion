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
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Silkscreen {
            continue;
        }
        for object in &layer.objects {
            if !matches!(object.kind, ObjectKind::Trace | ObjectKind::Arc) {
                continue;
            }
            if !below_minimum(object.width.get(), profile.silkscreen_width_nm) {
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
                layer_index: Some(layer_index),
                measured_nm: object.width.get(),
                limit_nm: profile.silkscreen_width_nm,
                position_nm: [point.x.get(), point.y.get()],
                message: "silkscreen stroke is thinner than the profile allows".to_owned(),
                sites: Vec::new(),
            });
        }
    }
}

/// Silkscreen must not touch exposed copper.
///
/// The reference is a **pad** — a copper flash — not a mask opening: ink over a
/// trace is ordinary artwork, ink over a pad is a defect. The gap is measured
/// edge to edge between the ink and the pad, with the ink's own stroke width
/// taken into account, and the rule reports one row per layer with the count of
/// offending objects and the closest gap.
pub(crate) fn check_silkscreen_over_pad(
    board: &Board,
    profile: &Profile,
    findings: &mut Vec<Finding>,
) {
    use crate::shape::{index_layer, nearest};
    use rstar::RTree;

    let clearance = profile.silkscreen_clearance_nm;
    if clearance <= 0 {
        return;
    }
    let margin = Nm::new(clearance).to_mm();

    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Silkscreen {
            continue;
        }
        // A silkscreen layer with no side covers both faces; compare it with the
        // pads it could actually be printed over.
        let sides: &[etcharion_model::LayerSide] = if layer.side == etcharion_model::LayerSide::None
        {
            &[
                etcharion_model::LayerSide::Top,
                etcharion_model::LayerSide::Bottom,
            ]
        } else {
            std::slice::from_ref(&layer.side)
        };
        let mut pads = Vec::new();
        for (copper_index, copper) in board.layers.iter().enumerate() {
            if copper.kind() != LayerKind::Copper || !sides.contains(&copper.side) {
                continue;
            }
            pads.extend(index_layer(
                copper,
                copper_index,
                margin,
                &[ObjectKind::Flash],
            ));
        }
        if pads.is_empty() {
            continue;
        }
        let tree = RTree::bulk_load(pads);

        let mut touching = 0_usize;
        let mut closest: Option<(i64, [i64; 2])> = None;
        for object in &layer.objects {
            let Some((gap, _)) = nearest(&tree, layer, object, clearance) else {
                continue;
            };
            if !below_minimum(gap, clearance) {
                continue;
            }
            if gap == 0 {
                touching += 1;
            }
            if closest.is_none_or(|(current, _)| gap < current) {
                let position = layer
                    .object_points(object)
                    .first()
                    .copied()
                    .unwrap_or(etcharion_model::Point::ORIGIN);
                closest = Some((gap, [position.x.get(), position.y.get()]));
            }
        }
        let Some((gap, position)) = closest else {
            continue;
        };
        findings.push(Finding {
            rule: "silkscreen.pad_clearance".to_owned(),
            severity: Severity::Warning,
            // The count is the number of objects that actually touch a pad,
            // which is what a reviewer acts on; the closest gap in the
            // measurement below says how bad the rest are.
            count: touching.max(1),
            layer: layer.name.clone(),
            layer_index: Some(layer_index),
            measured_nm: gap,
            limit_nm: clearance,
            position_nm: position,
            message: format!(
                "silkscreen is closer to a pad than the profile allows ({touching} touching)"
            ),
            sites: Vec::new(),
        });
    }
}
