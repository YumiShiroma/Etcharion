//! The bridge template tests: rows, hit testing, arcs and layout clamps.

mod tests {
    use super::super::super::tabs::hole_offsets;
    use super::super::super::*;

    #[test]
    fn the_default_template_is_the_three_by_two_three_hole_tab() {
        let tab = Tab::default_at([10.0, 20.0]);
        assert_eq!(tab.depth_mm, 2.0);
        assert_eq!(tab.width_mm, 3.0);
        assert_eq!(tab.holes, 3);
        assert_eq!(tab.pitch_mm, 0.75);
        assert_eq!(tab.hole_mm, 0.5);
        assert!(tab.copper_free);
        assert_eq!(tab.rows, TabRows::Both);
        assert_eq!(tab_hole_centres(&tab).len(), 6, "two rows of three");
    }

    #[test]
    fn the_hit_test_takes_the_tab_under_the_cursor_and_not_one_five_millimetres_away() {
        let tab = Tab::default_at([10.0, 10.0]);
        assert!(tab_contains(&tab, [10.0, 10.0]));
        assert!(tab_contains(&tab, [11.4, 9.1]), "inside the 3 × 2 bridge");
        assert!(!tab_contains(&tab, [15.0, 10.0]), "five millimetres away");
        let mut turned = tab;
        turned.angle_deg = 90.0;
        assert!(tab_contains(&turned, [10.0, 11.4]), "width turns to y");
        assert!(
            !tab_contains(&turned, [11.2, 10.0]),
            "depth is 1 mm each way"
        );
    }

    #[test]
    fn turning_a_tab_swaps_the_hole_rows_orientation() {
        let tab = Tab::default_at([0.0, 0.0]);
        let row = tab_hole_centres(&tab);
        assert!(
            row.iter().all(|point| point[1].abs() > 0.99),
            "two rows at ±1"
        );
        let mut turned = tab;
        turned.angle_deg = 90.0;
        let row = tab_hole_centres(&turned);
        assert!(row.iter().all(|point| point[0].abs() > 0.99), "across y");
    }

    #[test]
    fn a_row_is_symmetric_and_keeps_the_ligament_pitch() {
        let offsets = hole_offsets(
            5,
            mm(TAB_PITCH_MM).get(),
            mm(TAB_HOLE_MM).get(),
            mm(4.5).get(),
            mm(2.5).get(),
        );
        assert_eq!(offsets.len(), 5);
        assert!((offsets[0] + offsets[4]).abs() < 1.0, "centred");
        for pair in offsets.windows(2) {
            assert!((pair[1] - pair[0] - mm(TAB_PITCH_MM).get() as f64).abs() < 1.0);
        }
    }

    #[test]
    fn a_tabs_waist_is_an_arc_of_half_the_depth_and_the_samples_stay_on_it() {
        let tab = Tab::default_at([10.0, 20.0]);
        let contour = tab_contour_arcs(&tab);
        assert!(!contour.arcs.is_empty(), "the waist carries arc hints");
        let radius_nm = mm(tab.depth_mm).get() as f64 / 2.0;
        let waist = contour
            .arcs
            .iter()
            .filter(|arc| {
                let from = contour.points[arc.edge as usize];
                let centre = [
                    arc.spec.centre.x.get() as f64 / 1e6,
                    arc.spec.centre.y.get() as f64 / 1e6,
                ];
                let radius = (from[0] - centre[0]).hypot(from[1] - centre[1]) * 1e6;
                (radius - radius_nm).abs() < 1.0
            })
            .count();
        assert_eq!(waist, 2, "one bite arc on each short side");
        for arc in &contour.arcs {
            let centre = [
                arc.spec.centre.x.get() as f64 / 1e6,
                arc.spec.centre.y.get() as f64 / 1e6,
            ];
            let start = arc.edge as usize;
            let end = arc.to as usize;
            let radius =
                (contour.points[start][0] - centre[0]).hypot(contour.points[start][1] - centre[1]);
            let samples = if end > start {
                &contour.points[start..=end]
            } else {
                &contour.points[start..]
            };
            for point in samples {
                let distance = (point[0] - centre[0]).hypot(point[1] - centre[1]);
                assert!(
                    (distance - radius).abs() <= 1e-3,
                    "a sample is {distance} mm from a {radius} mm arc"
                );
            }
        }
    }

    #[test]
    fn a_square_tab_keeps_the_four_corner_fillets_as_arcs() {
        let tab = Tab {
            width_mm: 1.0,
            depth_mm: 2.0,
            ..Tab::default_at([0.0, 0.0])
        };
        let contour = tab_contour_arcs(&tab);
        assert_eq!(contour.arcs.len(), 6, "two bites and four fillets");
        let radii = contour
            .arcs
            .iter()
            .map(|arc| {
                let from = contour.points[arc.edge as usize];
                let centre = [
                    arc.spec.centre.x.get() as f64 / 1e6,
                    arc.spec.centre.y.get() as f64 / 1e6,
                ];
                (from[0] - centre[0]).hypot(from[1] - centre[1])
            })
            .collect::<Vec<_>>();
        assert!(
            radii.iter().any(|radius| (*radius - 1.0).abs() < 1e-6),
            "the bites use depth / 2"
        );
        assert!(
            radii.iter().any(|radius| (*radius - 0.2).abs() < 1e-6),
            "the fillet is clamped by the room the floor leaves"
        );
    }

    #[test]
    fn a_short_seam_drops_the_margin_before_the_ligament() {
        // 3 × 0.5 + 2 × 0.25 = 2.0 mm without margins.
        let bare = bridge_layout(3, 0.5, 2.4);
        assert_eq!(bare.width_mm, 2.0);
        assert_eq!(bare.edge_margin_mm, 0.0);
        assert_eq!(bare.pitch_mm, 0.75, "the ligament is untouched");
        let tight = bridge_layout(3, 0.5, 2.0);
        assert_eq!(tight.width_mm, 2.0);
        assert_eq!(tight.edge_margin_mm, 0.0);
        let floored = bridge_layout(3, 0.5, 1.9);
        assert_eq!(floored.width_mm, 1.9);
        assert!((floored.pitch_mm - 0.5 - 0.2).abs() < 1e-9);
    }
}
