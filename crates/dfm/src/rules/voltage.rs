//! The voltage a copper pair is judged at.
//!
//! A net's peak voltage lives on the board under the `.N` name the artwork
//! states. This module turns two objects into the magnitude the IPC table needs:
//! the difference when both sides state a value, the one value against zero when
//! only one does, and the profile-wide fallback when neither does.

use crate::*;

/// The voltage a pair is judged at, and the nets that stated it.
#[derive(Clone, Debug)]
pub(crate) struct PairVolts<'a> {
    /// Magnitude used for the IPC lookup.
    pub(crate) volts: f64,
    /// The net on the left and, when both sides are known, the net on the
    /// right. One name with no second side means the other side is ground.
    pub(crate) left: Option<&'a str>,
    /// The second net, when both objects carry a known voltage.
    pub(crate) right: Option<&'a str>,
}

impl PairVolts<'_> {
    /// The pair and its difference, when a per-net value set the voltage.
    pub(crate) fn describe(&self) -> Option<String> {
        let left = self.left?;
        Some(match self.right {
            Some(right) => format!("{left}–{right}, {:.3} V", self.volts),
            None => format!("{left} against ground, {:.3} V", self.volts),
        })
    }
}

/// The peak voltage one copper object's net states, if it states one.
pub(crate) fn object_voltage(
    board: &Board,
    layer_index: usize,
    object_index: usize,
) -> Option<(&str, f64)> {
    let layer = board.layers.get(layer_index)?;
    let object = layer.objects.get(object_index)?;
    let name = layer
        .object_attributes(object)
        .and_then(|attributes| attributes.get(".N"))
        .map(String::as_str)
        .filter(|name| !name.is_empty())?;
    let volts = board.net_voltages.get(name).copied()?;
    Some((name, volts))
}

/// The voltage a pair is judged at.
///
/// Both nets known: the difference. One known: its magnitude against zero,
/// because the other side is assumed ground. Neither known: the profile-wide
/// `voltage_v`, which is the conservative fallback the rule used before nets
/// could carry a value.
pub(crate) fn pair_volts<'a>(
    board: &'a Board,
    profile: &Profile,
    layer_index: usize,
    left: usize,
    right: usize,
) -> PairVolts<'a> {
    let left_net = object_voltage(board, layer_index, left);
    let right_net = object_voltage(board, layer_index, right);
    match (left_net, right_net) {
        (Some((left_name, left_v)), Some((right_name, right_v))) => PairVolts {
            volts: (left_v - right_v).abs(),
            left: Some(left_name),
            right: Some(right_name),
        },
        (Some((name, volts)), None) | (None, Some((name, volts))) => PairVolts {
            volts,
            left: Some(name),
            right: None,
        },
        (None, None) => PairVolts {
            volts: profile.voltage_v,
            left: None,
            right: None,
        },
    }
}

/// The largest voltage any pair on one layer can have.
///
/// Every stated value is positive, so a pair of known nets differs by at most
/// the largest one, and a pair with one unknown side uses that value against
/// zero. A pair with no stated value uses the profile value. The maximum of
/// the two sources is therefore a safe query width.
pub(crate) fn layer_net_voltage(
    board: &Board,
    layer_index: usize,
    layer: &etcharion_model::Layer,
) -> f64 {
    layer
        .objects
        .iter()
        .enumerate()
        .filter_map(|(index, _)| object_voltage(board, layer_index, index))
        .map(|(_, volts)| volts)
        .fold(0.0_f64, f64::max)
}
