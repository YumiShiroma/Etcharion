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
            Tool::Cut,
            Tool::Via,
            Tool::Net,
            Tool::Connect,
            Tool::DrawTrace,
            Tool::NewAperture,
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
            Tool::Tables,
            Tool::Labels,
            Tool::BuildPanel,
            Tool::GeneratePaste,
            Tool::ExtractNets,
            Tool::Checklist,
        ] {
            assert!(!tool.edits_board(), "{tool:?} is not an edit");
        }
    }
}
