//! Fabrication limits: one JSON document per process.
//!
//! A profile is data, not code. Limits that a fabricator quotes per layer count
//! are stored twice and resolved once, in [`Profile::resolve`], from the board
//! itself.

use etcharion_model::{Board, LayerKind};

use serde::{Deserialize, Serialize};

use crate::DfmError;

pub(crate) const JLCPCB: &str = include_str!("../profiles/jlcpcb.json");
pub(crate) const REZONIT: &str = include_str!("../profiles/rezonit.json");

/// One fabrication limit set.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Profile {
    /// Identifier, used on the command line.
    pub id: String,
    /// Human name.
    pub name: String,
    /// Minimum trace width on a one- or two-layer board.
    pub trace_width_nm: i64,
    /// Minimum trace width on a multilayer board, where the process is finer.
    #[serde(default)]
    pub trace_width_multilayer_nm: Option<i64>,
    /// Minimum copper distance to the board edge.
    pub copper_to_edge_nm: i64,
    /// Minimum copper-to-copper spacing on a one- or two-layer board.
    #[serde(default)]
    pub spacing_nm: i64,
    /// Minimum copper-to-copper spacing on a multilayer board.
    #[serde(default)]
    pub spacing_multilayer_nm: Option<i64>,
    /// Smallest drill on a one- or two-layer board.
    pub drill_min_nm: i64,
    /// Smallest drill on a multilayer board, where the process is finer.
    #[serde(default)]
    pub drill_min_nm_multilayer: Option<i64>,
    /// Largest drill the process can make.
    pub drill_max_nm: i64,
    /// Smallest laser-drilled microvia.
    #[serde(default)]
    pub microvia_min_nm: Option<i64>,
    /// Largest laser-drilled microvia.
    #[serde(default)]
    pub microvia_max_nm: Option<i64>,
    /// Smallest board, as width and height.
    pub board_min_nm: [i64; 2],
    /// Largest board, as width and height.
    pub board_max_nm: [i64; 2],
    /// Minimum annular ring on a one- or two-layer board.
    #[serde(default)]
    pub annular_nm: i64,
    /// Minimum annular ring on a multilayer board.
    #[serde(default)]
    pub annular_multilayer_nm: Option<i64>,
    /// Largest board thickness divided by drill diameter.
    #[serde(default)]
    pub aspect_max: f32,
    /// Smallest allowed mask opening beyond the copper pad.
    #[serde(default)]
    pub mask_expansion_min_nm: i64,
    /// Largest allowed mask opening beyond the copper pad.
    #[serde(default)]
    pub mask_expansion_max_nm: i64,
    /// Minimum silkscreen stroke width.
    #[serde(default)]
    pub silkscreen_width_nm: i64,
    /// Clearance between silkscreen and a mask opening.
    #[serde(default)]
    pub silkscreen_clearance_nm: i64,
    /// Minimum web between two solder-mask openings.
    #[serde(default)]
    pub mask_web_nm: i64,
    /// Minimum distance from a solder-mask opening to copper it does not expose.
    #[serde(default)]
    pub mask_trace_clearance_nm: i64,
    /// Minimum stencil wall of a paste opening, area divided by perimeter.
    #[serde(default)]
    pub paste_wall_nm: i64,
    /// Minimum copper web between two drilled holes.
    #[serde(default)]
    pub hole_spacing_nm: i64,
}

impl Profile {
    /// The same profile with the layer-count variants resolved for `board`.
    ///
    /// A fabricator quotes tighter limits once a board has inner layers, so the
    /// rule code reads one number per limit and this function picks it. The
    /// choice is made from the board, not from a command-line flag: a flag can
    /// disagree with the geometry it is describing.
    #[must_use]
    pub fn resolve(&self, board: &Board) -> Self {
        let multilayer = board
            .layers
            .iter()
            .filter(|layer| layer.kind() == LayerKind::Copper)
            .count()
            > 2;
        let mut profile = self.clone();
        if multilayer {
            profile.trace_width_nm = self
                .trace_width_multilayer_nm
                .unwrap_or(self.trace_width_nm);
            profile.spacing_nm = self.spacing_multilayer_nm.unwrap_or(self.spacing_nm);
            profile.annular_nm = self.annular_multilayer_nm.unwrap_or(self.annular_nm);
            if let Some(minimum) = self.drill_min_nm_multilayer {
                profile.drill_min_nm = minimum;
            }
        }
        profile
    }

    /// Loads a built-in profile by identifier.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::UnknownProfile`] for anything but the built-ins.
    pub fn built_in(id: &str) -> Result<Self, DfmError> {
        let text = match id.to_ascii_lowercase().as_str() {
            "jlcpcb" => JLCPCB,
            "rezonit" => REZONIT,
            other => return Err(DfmError::UnknownProfile(other.to_owned())),
        };
        etcharion_model::json::from_str(text).map_err(|error| DfmError::Profile(error.to_string()))
    }

    /// Lists the built-in profiles.
    #[must_use]
    pub fn available() -> &'static [&'static str] {
        &["jlcpcb", "rezonit"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_serialises_and_reads_back() {
        let profile = Profile::built_in("jlcpcb").expect("built-in");
        let text = serde_json::to_string_pretty(&profile).expect("serialise");
        let back: Profile = serde_json::from_str(&text).expect("deserialise");
        assert_eq!(back.id, profile.id);
        assert_eq!(back.trace_width_nm, profile.trace_width_nm);
        assert_eq!(back.drill_max_nm, profile.drill_max_nm);
    }
}
