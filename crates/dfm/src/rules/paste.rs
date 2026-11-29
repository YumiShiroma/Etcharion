//! paste rules.

use crate::*;

/// A paste opening needs enough area per unit of wall for the paste to release.
///
/// The stencil wall is the opening area divided by its perimeter, in
/// millimetres: the usual 0.5 area ratio on a 0.12 mm stencil is a 0.06 mm wall.
/// It is a stand-in until the stencil thickness is known, so a violation is a
/// warning about the aperture, not about the process.
pub(crate) fn check_paste_wall(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let limit_nm = profile.paste_wall_nm;
    if limit_nm <= 0 {
        return;
    }
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Paste {
            continue;
        }
        let mut count = 0_usize;
        let mut thinnest: Option<(i64, [i64; 2])> = None;
        for object in &layer.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let ring = crate::object_ring(layer, object);
            if ring.len() < 3 {
                continue;
            }
            let Some(wall) = wall_nm(&ring) else {
                continue;
            };
            if !below_minimum(wall, limit_nm) {
                continue;
            }
            count += 1;
            let Some(point) = ring.first() else {
                continue;
            };
            if thinnest.is_none_or(|(current, _)| wall < current) {
                thinnest = Some((wall, [point.x.get(), point.y.get()]));
            }
        }
        if let Some((wall, position)) = thinnest {
            findings.push(Finding {
                rule: "paste.stencil_wall".to_owned(),
                severity: Severity::Warning,
                count,
                layer: layer.name.clone(),
                layer_index: Some(layer_index),
                measured_nm: wall,
                limit_nm,
                position_nm: position,
                message: "paste opening is below the stencil-wall minimum".to_owned(),
                sites: Vec::new(),
            });
        }
    }
}

/// The area ratio of a paste opening: area divided by wall area.
///
/// IPC-7525B states the limit as a ratio, not a wall width, and it needs the
/// stencil thickness. When the profile does not carry it, the rule reports that
/// it cannot measure instead of assuming 0.12 mm.
pub(crate) fn check_paste_area_ratio(
    board: &Board,
    profile: &Profile,
    findings: &mut Vec<Finding>,
) {
    let threshold = f64::from(profile.paste_area_ratio_min);
    if threshold <= 0.0 {
        return;
    }
    let source = profile.source_text("paste_area_ratio_min");
    let thickness = profile.stencil_thickness_nm;
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Paste || layer.is_empty() {
            continue;
        }
        if thickness <= 0 {
            findings.push(Finding {
                rule: "paste.area_ratio".to_owned(),
                severity: Severity::Info,
                count: 1,
                layer: layer.name.clone(),
                layer_index: Some(layer_index),
                measured_nm: 0,
                limit_nm: (threshold * 1e6).round() as i64,
                position_nm: [0, 0],
                message: format!(
                    "stencil thickness is unknown; paste area ratio not measured (the profile needs {threshold:.2}; {source})"
                ),
                sites: Vec::new(),
            });
            continue;
        }
        let mut count = 0_usize;
        let mut worst: Option<(f64, [i64; 2])> = None;
        for object in &layer.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let ring = crate::object_ring(layer, object);
            if ring.len() < 3 {
                continue;
            }
            let Some(ratio) = area_ratio(&ring, thickness) else {
                continue;
            };
            if ratio >= threshold {
                continue;
            }
            count += 1;
            let Some(point) = ring.first() else {
                continue;
            };
            if worst.is_none_or(|(current, _)| ratio < current) {
                worst = Some((ratio, [point.x.get(), point.y.get()]));
            }
        }
        let Some((ratio, position)) = worst else {
            continue;
        };
        findings.push(Finding {
            rule: "paste.area_ratio".to_owned(),
            severity: Severity::Warning,
            count,
            layer: layer.name.clone(),
            layer_index: Some(layer_index),
            measured_nm: (ratio * 1e6).round() as i64,
            limit_nm: (threshold * 1e6).round() as i64,
            position_nm: position,
            message: format!(
                "paste area ratio is {ratio:.3}, below the profile minimum {threshold:.2} ({source})"
            ),
            sites: Vec::new(),
        });
    }
}

/// Area divided by wall area, with the thickness in nanometres.
fn area_ratio(ring: &[Point], thickness_nm: i64) -> Option<f64> {
    let area = shoelace(ring);
    let perimeter = perimeter(ring);
    if area == 0 || perimeter == 0 || thickness_nm <= 0 {
        return None;
    }
    let area_mm = (area / 2) as f64 / 1e12;
    let perimeter_mm = perimeter as f64 / 1e6;
    let thickness_mm = thickness_nm as f64 / 1e6;
    Some(area_mm / (perimeter_mm * thickness_mm))
}

/// Area divided by perimeter, in nanometres.
fn wall_nm(ring: &[Point]) -> Option<i64> {
    let area = shoelace(ring);
    let perimeter = perimeter(ring);
    if area == 0 || perimeter == 0 {
        return None;
    }
    Some(((area / 2) as f64 / perimeter as f64).round() as i64)
}

fn shoelace(ring: &[Point]) -> i128 {
    let mut sum = 0_i128;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        sum += i128::from(a.x.get()) * i128::from(b.y.get())
            - i128::from(b.x.get()) * i128::from(a.y.get());
    }
    sum.abs()
}

fn perimeter(ring: &[Point]) -> i128 {
    let mut sum = 0_i128;
    for index in 0..ring.len() {
        let a = ring[index];
        let b = ring[(index + 1) % ring.len()];
        let dx = (b.x.get() - a.x.get()) as f64;
        let dy = (b.y.get() - a.y.get()) as f64;
        sum += (dx * dx + dy * dy).sqrt().round() as i128;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(size_nm: i64) -> Vec<Point> {
        vec![
            Point::new(Nm::ZERO, Nm::ZERO),
            Point::new(Nm::new(size_nm), Nm::ZERO),
            Point::new(Nm::new(size_nm), Nm::new(size_nm)),
            Point::new(Nm::ZERO, Nm::new(size_nm)),
        ]
    }

    #[test]
    fn a_span_beyond_the_narrow_range_keeps_its_exact_length() {
        // 3 m is 3_000_000_000 nm, past i32's 2_147_483_647. Casting each
        // difference through i32 wrapped it to -1_294_967_296, so this
        // perimeter read 5_179_869_184 nm instead of 12_000_000_000.
        assert_eq!(perimeter(&square(3_000_000_000)), 12_000_000_000);
    }

    #[test]
    fn the_wall_of_a_square_is_a_quarter_of_its_side() {
        // area = s², perimeter = 4s, so area / perimeter = s / 4.
        assert_eq!(wall_nm(&square(400_000)), Some(100_000));
        assert_eq!(wall_nm(&square(200_000)), Some(50_000));
    }

    fn paste_board(size_nm: i64) -> Board {
        let mut layer = etcharion_model::Layer::new(
            "F.Paste",
            LayerKind::Paste,
            etcharion_model::LayerSide::Top,
        );
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: etcharion_model::ApertureShape::Rectangle {
                    width: Nm::new(size_nm),
                    height: Nm::new(size_nm),
                    rotation: etcharion_model::Deg::ZERO,
                    corner: etcharion_model::CornerStyle::Square,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: etcharion_model::Nm::ZERO,
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::ZERO, Nm::ZERO)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board
    }

    fn ratio_profile() -> crate::Profile {
        let mut profile = crate::Profile::empty("test", "Test");
        profile.paste_area_ratio_min = 0.66;
        profile.stencil_thickness_nm = 120_000;
        profile
    }

    #[test]
    fn a_small_opening_fails_the_area_ratio() {
        let mut findings = Vec::new();
        check_paste_area_ratio(&paste_board(200_000), &ratio_profile(), &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "paste.area_ratio");
        assert_eq!(findings[0].severity, Severity::Warning);
        assert_eq!(findings[0].limit_nm, 660_000);
    }

    #[test]
    fn a_large_opening_passes_the_area_ratio() {
        let mut findings = Vec::new();
        check_paste_area_ratio(&paste_board(600_000), &ratio_profile(), &mut findings);
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn a_missing_stencil_thickness_is_reported_not_guessed() {
        let mut profile = ratio_profile();
        profile.stencil_thickness_nm = 0;
        let mut findings = Vec::new();
        check_paste_area_ratio(&paste_board(600_000), &profile, &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].severity, Severity::Info);
        assert!(findings[0].message.contains("unknown"));
    }

    #[test]
    fn a_small_square_is_below_the_default_minimum() {
        let mut layer = etcharion_model::Layer::new(
            "F.Paste",
            LayerKind::Paste,
            etcharion_model::LayerSide::Top,
        );
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: etcharion_model::ApertureShape::Rectangle {
                    width: Nm::new(100_000),
                    height: Nm::new(100_000),
                    rotation: etcharion_model::Deg::ZERO,
                    corner: etcharion_model::CornerStyle::Square,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: etcharion_model::Nm::ZERO,
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::ZERO, Nm::ZERO)],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let mut profile = crate::tests::example_template().create_profile(
            "test",
            "Test",
            crate::Level::Advanced,
            35,
            2,
        );
        profile.paste_wall_nm = 60_000;
        let mut findings = Vec::new();
        check_paste_wall(&board, &profile, &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "paste.stencil_wall");
        assert_eq!(findings[0].measured_nm, 25_000);
        assert_eq!(findings[0].count, 1);
    }
}
