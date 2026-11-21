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

    /// Checks the limits a constructor cannot: no length may be negative and
    /// the aspect ratio must be finite.
    ///
    /// Zero is legal everywhere: a zero limit means the rule is switched off,
    /// which is how the shipped profiles disable a check they do not quote.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::Invalid`] naming the key and the value.
    pub fn validate(&self) -> Result<(), DfmError> {
        let lengths = [
            ("trace_width_nm", self.trace_width_nm),
            ("copper_to_edge_nm", self.copper_to_edge_nm),
            ("spacing_nm", self.spacing_nm),
            ("drill_min_nm", self.drill_min_nm),
            ("drill_max_nm", self.drill_max_nm),
            ("annular_nm", self.annular_nm),
            ("mask_expansion_min_nm", self.mask_expansion_min_nm),
            ("mask_expansion_max_nm", self.mask_expansion_max_nm),
            ("silkscreen_width_nm", self.silkscreen_width_nm),
            ("silkscreen_clearance_nm", self.silkscreen_clearance_nm),
            ("mask_web_nm", self.mask_web_nm),
            ("mask_trace_clearance_nm", self.mask_trace_clearance_nm),
            ("paste_wall_nm", self.paste_wall_nm),
            ("hole_spacing_nm", self.hole_spacing_nm),
            ("board_min_nm[0]", self.board_min_nm[0]),
            ("board_min_nm[1]", self.board_min_nm[1]),
            ("board_max_nm[0]", self.board_max_nm[0]),
            ("board_max_nm[1]", self.board_max_nm[1]),
        ];
        for (key, value) in lengths {
            if value < 0 {
                return Err(DfmError::Invalid {
                    key,
                    value: value.to_string(),
                    reason: "a length cannot be negative",
                });
            }
        }
        let optional_lengths = [
            ("trace_width_multilayer_nm", self.trace_width_multilayer_nm),
            ("spacing_multilayer_nm", self.spacing_multilayer_nm),
            ("drill_min_nm_multilayer", self.drill_min_nm_multilayer),
            ("microvia_min_nm", self.microvia_min_nm),
            ("microvia_max_nm", self.microvia_max_nm),
            ("annular_multilayer_nm", self.annular_multilayer_nm),
        ];
        for (key, value) in optional_lengths {
            if let Some(value) = value
                && value < 0
            {
                return Err(DfmError::Invalid {
                    key,
                    value: value.to_string(),
                    reason: "a length cannot be negative",
                });
            }
        }
        if !self.aspect_max.is_finite() || self.aspect_max < 0.0 {
            return Err(DfmError::Invalid {
                key: "aspect_max",
                value: self.aspect_max.to_string(),
                reason: "an aspect ratio must be finite and not negative",
            });
        }
        Ok(())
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
        let profile: Self = etcharion_model::json::from_str(text)
            .map_err(|error| DfmError::Profile(error.to_string()))?;
        profile.validate()?;
        Ok(profile)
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

    #[test]
    fn a_negative_limit_is_refused_with_its_key_and_value() {
        let mut profile = Profile::built_in("jlcpcb").expect("built-in");
        profile.trace_width_nm = -5;
        let error = profile.validate().expect_err("a negative width");
        let text = error.to_string();
        assert!(text.contains("trace_width_nm"), "{text}");
        assert!(text.contains("-5"), "{text}");
    }

    #[test]
    fn a_zero_limit_still_means_the_check_is_off() {
        let mut profile = Profile::built_in("jlcpcb").expect("built-in");
        profile.mask_expansion_min_nm = 0;
        profile.validate().expect("zero is legal");
    }

    #[test]
    fn both_shipped_profiles_pass_their_own_checks() {
        for id in Profile::available() {
            Profile::built_in(id).expect("a shipped profile is valid");
        }
    }
}
