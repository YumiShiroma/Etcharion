//! board rules.

use crate::*;

pub(crate) fn check_board_size(board: &Board, profile: &Profile, findings: &mut Vec<Finding>) {
    let Some(bounds) = board.bounds() else {
        return;
    };
    let width = bounds.width().get();
    let height = bounds.height().get();
    let [minimum_width, minimum_height] = profile.board_min_nm;
    let [maximum_width, maximum_height] = profile.board_max_nm;
    // An empty profile quotes no size, so there is nothing to compare with:
    // zero on both sides means the rule is switched off, not that no board fits.
    if minimum_width == 0 && minimum_height == 0 && maximum_width == 0 && maximum_height == 0 {
        return;
    }

    if below_minimum(width, minimum_width) || below_minimum(height, minimum_height) {
        findings.push(Finding {
            rule: "board.size".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: String::new(),
            layer_index: None,
            measured_nm: width.min(height),
            limit_nm: minimum_width.min(minimum_height),
            position_nm: [bounds.min().x.get(), bounds.min().y.get()],
            message: "board is smaller than the profile accepts".to_owned(),
            sites: Vec::new(),
        });
    }
    if width > maximum_width || height > maximum_height {
        findings.push(Finding {
            rule: "board.size".to_owned(),
            severity: Severity::Error,
            count: 1,
            layer: String::new(),
            layer_index: None,
            measured_nm: width.max(height),
            limit_nm: maximum_width.max(maximum_height),
            position_nm: [bounds.min().x.get(), bounds.min().y.get()],
            message: "board is larger than the profile accepts".to_owned(),
            sites: Vec::new(),
        });
    }
}

/// A board needs an outline to be routed or depanelized.
///
/// The reference engine raises the same warning, and it is the one finding a
/// board made of a single copper layer should always produce.
pub(crate) fn check_outline(board: &Board, findings: &mut Vec<Finding>) {
    if board
        .layers
        .iter()
        .any(|layer| layer.kind() == LayerKind::Outline && !layer.is_empty())
    {
        return;
    }
    findings.push(Finding {
        rule: "outline.missing".to_owned(),
        severity: Severity::Warning,
        count: 1,
        layer: String::new(),
        layer_index: None,
        measured_nm: 0,
        limit_nm: 0,
        position_nm: [0, 0],
        message: "board has no outline layer".to_owned(),
        sites: Vec::new(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_without_an_outline_is_reported() {
        let board = Board::new();
        let mut findings = Vec::new();
        check_outline(&board, &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "outline.missing");
        assert_eq!(findings[0].severity, Severity::Warning);
    }

    #[test]
    fn an_empty_outline_layer_does_not_count() {
        let mut board = Board::new();
        board.push(etcharion_model::Layer::new(
            "Edge",
            LayerKind::Outline,
            etcharion_model::LayerSide::None,
        ));
        let mut findings = Vec::new();
        check_outline(&board, &mut findings);
        assert_eq!(findings.len(), 1, "an empty outline is no outline");
    }
}
