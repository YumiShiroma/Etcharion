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
    for layer in &board.layers {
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
            if wall >= limit_nm {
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
                measured_nm: wall,
                limit_nm,
                position_nm: position,
                message: "paste opening is below the stencil-wall minimum".to_owned(),
                sites: Vec::new(),
            });
        }
    }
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
        let dx = f64::from((b.x.get() - a.x.get()) as i32);
        let dy = f64::from((b.y.get() - a.y.get()) as i32);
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
    fn the_wall_of_a_square_is_a_quarter_of_its_side() {
        // area = s², perimeter = 4s, so area / perimeter = s / 4.
        assert_eq!(wall_nm(&square(400_000)), Some(100_000));
        assert_eq!(wall_nm(&square(200_000)), Some(50_000));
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
        let mut profile = crate::Template::rezonit().create_profile(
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
