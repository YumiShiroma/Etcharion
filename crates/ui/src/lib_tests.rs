mod unit_tests {
    use crate::*;

    #[test]
    fn a_millimetre_is_thirty_nine_mils() {
        // The interface used to show inches under the name "mil": one
        // millimetre came out as 0.0394, a thousand times too small.
        assert_eq!(unit_scale(false), 1.0);
        assert!((unit_scale(true) - 39.370_078_740_157_48).abs() < 1e-9);
        assert!(
            (25.4 * MIL_PER_MM - 1000.0).abs() < 1e-9,
            "an inch is a thousand mils"
        );
        let mm = 12.5;
        let back = mm * MIL_PER_MM / MIL_PER_MM;
        assert!((back - mm).abs() < 1e-12);
    }
}

mod filter_tests {
    use crate::*;

    #[test]
    fn a_closed_bucket_is_out_of_reach_and_an_open_one_is_not() {
        let mut filter = SelectionFilter::default();
        assert!(filter.allows(LayerKind::Copper));
        assert!(filter.allows(LayerKind::SolderMask));

        let index = SelectionFilter::KINDS
            .iter()
            .position(|kind| *kind == LayerKind::SolderMask)
            .unwrap();
        filter.kinds[index] = false;
        assert!(!filter.allows(LayerKind::SolderMask));
        assert!(filter.allows(LayerKind::Copper));
    }
}

mod tool_tests {
    use crate::*;

    #[test]
    fn the_panel_refuses_the_tools_that_write_the_board() {
        for tool in [
            Tool::Delete,
            Tool::Move,
            Tool::Undo,
            Tool::Redo,
            Tool::Pour,
            Tool::Trim,
            Tool::Via,
            Tool::Net,
            Tool::Connect,
            Tool::DrawTrace,
            Tool::NewAperture,
            Tool::StencilAperture,
            Tool::Apply,
        ] {
            assert!(tool.edits_board(), "{tool:?} writes the board");
        }
    }

    #[test]
    fn view_and_build_tools_stay_available_on_the_panel() {
        // The panel is made from the source, and the stencil exports from it,
        // so those commands must survive the guard.
        for tool in [
            Tool::Fit,
            Tool::FitWindow,
            Tool::Dfm,
            Tool::Stackup,
            Tool::Labels,
            Tool::BuildPanel,
            Tool::PlaceTab,
            Tool::GeneratePaste,
            Tool::ExtractNets,
            Tool::Checklist,
        ] {
            assert!(!tool.edits_board(), "{tool:?} is not an edit");
        }
    }

    #[test]
    fn a_switched_off_net_is_not_picked_but_objects_outside_a_net_stay() {
        let mut filter = SelectionFilter::default();
        assert!(
            filter.allows_net(None),
            "an unconnected pad stays reachable"
        );
        assert!(filter.allows_net(Some(3)));
        filter.nets_off.insert(3);
        assert!(!filter.allows_net(Some(3)));
        assert!(filter.allows_net(Some(4)));
        assert!(
            filter.allows_net(None),
            "a switched-off net must not take the rest of the board with it"
        );
    }
}

mod finding_search_tests {

    fn finding(rule: &str, layer: &str, message: &str) -> etcharion_dfm::Finding {
        etcharion_dfm::Finding {
            rule: rule.to_owned(),
            severity: etcharion_dfm::Severity::Error,
            layer: layer.to_owned(),
            layer_index: None,
            count: 1,
            measured_nm: 50_000,
            limit_nm: 100_000,
            position_nm: [0, 0],
            message: message.to_owned(),
            sites: Vec::new(),
        }
    }

    fn report() -> etcharion_dfm::Report {
        etcharion_dfm::Report {
            profile: "test".to_owned(),
            ipc_class: 2,
            template: None,
            level: None,
            foil_um: None,
            spacing: None,
            nets: 0,
            net_source: None,
            netlist: None,
            findings: vec![
                finding("copper.spacing", "F.Cu", "Close pair"),
                finding("drill.hole", "", "Small hole"),
            ],
            waived: Vec::new(),
        }
    }

    /// The rows the checklist keeps for a query, as `filtered_findings` counts
    /// them: severity is not part of this test, the search is.
    fn rows(needle: &str) -> usize {
        let text = crate::shell::finding_search_text(&report());
        let needle = needle.trim().to_lowercase();
        text.iter().filter(|hay| hay.contains(&needle)).count()
    }

    #[test]
    fn a_mixed_case_query_matches_rule_layer_and_message() {
        assert_eq!(rows("COPPER.SPACING"), 1, "rule, any case");
        assert_eq!(rows("f.cu"), 1, "layer, lowercased haystack");
        assert_eq!(rows("f.CU"), 1, "layer, mixed-case needle");
        assert_eq!(rows("Close pair"), 1, "message");
        assert_eq!(rows("drill"), 1);
        assert_eq!(rows("silk"), 0);
    }

    #[test]
    fn the_search_text_holds_all_three_fields() {
        let text = crate::shell::finding_search_text(&report());
        assert_eq!(text.len(), 2);
        assert_eq!(text[0], "copper.spacing f.cu close pair");
    }
}

mod layer_row_tests {
    use crate::*;

    #[test]
    fn a_row_carries_the_lowercase_name_and_type_the_search_uses() {
        let layer = etcharion_model::Layer::new(
            "F.Cu",
            etcharion_model::LayerKind::Copper,
            etcharion_model::LayerSide::Top,
        );
        let row = LayerRow::for_layer(&layer, true);
        assert_eq!(row.name_lower, "f.cu");
        assert_eq!(row.ty_lower, row.ty.to_string().to_lowercase());
        // The table lowercases the needle, so a mixed-case query still matches.
        let needle = "F.Cu".trim().to_lowercase();
        assert!(row.name_lower.contains(&needle));
        assert!(row.ty_lower.contains(&"TOP".trim().to_lowercase()));
    }
}

#[test]
fn a_hud_switch_is_only_honoured_in_a_developer_build() {
    assert!(
        crate::allowed_in_build(true, true),
        "a developer may turn it on"
    );
    assert!(!crate::allowed_in_build(true, false), "off stays off");
    assert!(
        !crate::allowed_in_build(false, true),
        "a release build does not honour a saved switch"
    );
    assert!(!crate::allowed_in_build(false, false));
}

#[test]
fn a_newly_opened_board_starts_on_its_first_layer() {
    assert_eq!(crate::shell::initial_active_layer(0), None);
    assert_eq!(crate::shell::initial_active_layer(1), Some(0));
    assert_eq!(crate::shell::initial_active_layer(13), Some(0));
}
