//! Per-net peak voltages as one undoable board edit.

use super::*;

/// The per-net voltage map before and after one command.
#[derive(Clone, Debug)]
pub struct NetVoltagesEdit {
    /// Map before the command.
    pub before: std::collections::BTreeMap<String, f64>,
    /// Map after the command.
    pub after: std::collections::BTreeMap<String, f64>,
}

impl Commit {
    /// A commit that changed only the per-net voltage map.
    #[must_use]
    pub fn net_voltages(
        label: impl Into<String>,
        before: std::collections::BTreeMap<String, f64>,
        after: std::collections::BTreeMap<String, f64>,
    ) -> Self {
        Self {
            label: label.into(),
            net_voltages: Some(NetVoltagesEdit { before, after }),
            ..Self::default()
        }
    }
}

/// Sets or clears one net's peak voltage as one undo step.
///
/// The map is board metadata, not artwork, so the command records the whole map
/// before and after instead of object snapshots. A blank name or a value that
/// is not positive and finite is refused by [`Board::set_net_voltage`] and
/// leaves both the board and the history untouched.
///
/// # Errors
///
/// Returns the model's [`etcharion_model::NetVoltageError`] for a blank name or
/// an invalid value.
pub fn set_net_voltage(
    board: &mut Board,
    history: &mut History,
    net: &str,
    volts: Option<f64>,
) -> Result<usize, etcharion_model::NetVoltageError> {
    let before = board.net_voltages.clone();
    board.set_net_voltage(net, volts)?;
    if board.net_voltages == before {
        return Ok(0);
    }
    let after = board.net_voltages.clone();
    history.push(Commit::net_voltages("set net voltage", before, after));
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_net_voltage_is_one_step_and_undo_restores_it() {
        let mut board = Board::new();
        board.set_net_voltage("VCC", Some(12.0)).expect("seed");
        let mut history = History::new(4);
        let before = board.net_voltages.clone();

        assert_eq!(
            set_net_voltage(&mut board, &mut history, "VCC", Some(240.0)).expect("set"),
            1
        );
        assert_eq!(board.net_voltage("VCC"), Some(240.0));
        assert_eq!(history.depth(), 1, "one voltage is one step");

        history.undo(&mut board).expect("undo");
        assert_eq!(board.net_voltages, before);
        history.redo(&mut board).expect("redo");
        assert_eq!(board.net_voltage("VCC"), Some(240.0));
    }

    #[test]
    fn an_invalid_net_voltage_leaves_no_step() {
        let mut board = Board::new();
        let mut history = History::new(4);
        assert!(set_net_voltage(&mut board, &mut history, "VCC", Some(0.0)).is_err());
        assert!(board.net_voltages.is_empty());
        assert_eq!(history.depth(), 0);
    }
}
