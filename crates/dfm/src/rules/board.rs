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

    if width < minimum_width || height < minimum_height {
        findings.push(Finding {
            rule: "board.size".to_owned(),
            severity: Severity::Error,
            layer: String::new(),
            measured_nm: width.min(height),
            limit_nm: minimum_width.min(minimum_height),
            position_nm: [bounds.min().x.get(), bounds.min().y.get()],
            message: "board is smaller than the profile accepts".to_owned(),
        });
    }
    if width > maximum_width || height > maximum_height {
        findings.push(Finding {
            rule: "board.size".to_owned(),
            severity: Severity::Error,
            layer: String::new(),
            measured_nm: width.max(height),
            limit_nm: maximum_width.max(maximum_height),
            position_nm: [bounds.min().x.get(), bounds.min().y.get()],
            message: "board is larger than the profile accepts".to_owned(),
        });
    }
}
