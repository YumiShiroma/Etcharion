//! Fabrication limits: one JSON document per user.
//!
//! A profile is data, not code. Limits that a fabricator quotes per layer count
//! are stored twice and resolved once, in [`Profile::resolve`], from the board
//! itself. No profile ships with the program: a fresh install has none, and the
//! first one is created from a fabricator's published capability table.

use std::collections::BTreeMap;
use std::path::Path;

use etcharion_model::{Board, LayerKind};

use serde::{Deserialize, Serialize};

use crate::DfmError;

/// Where one value in a profile came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum ValueSource {
    /// Copied from a template row, with the level and foil that were selected.
    Template {
        /// Template identifier, such as `rezonit`.
        template: String,
        /// Service level, such as `basic`.
        level: String,
        /// Copper foil thickness that was selected, when the row varies by it.
        #[serde(default)]
        foil_um: Option<u16>,
    },
    /// Changed by the user after the profile was created.
    Manual,
}

/// One fabrication limit set.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Profile {
    /// Identifier, used by the profile store.
    pub id: String,
    /// Human name.
    pub name: String,
    /// IPC performance class the limits are meant for: 1, 2 or 3.
    #[serde(default = "default_ipc_class")]
    pub ipc_class: u8,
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
    /// Where each value came from, keyed by the field name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, ValueSource>,
}

fn default_ipc_class() -> u8 {
    2
}

impl Profile {
    /// A profile with every limit switched off.
    ///
    /// Zero is the unset value for a length, an empty pair for a size and zero
    /// for the aspect ratio. DFM skips a limit that is unset instead of
    /// treating it as an impossible requirement.
    #[must_use]
    pub fn empty(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ipc_class: default_ipc_class(),
            trace_width_nm: 0,
            trace_width_multilayer_nm: None,
            copper_to_edge_nm: 0,
            spacing_nm: 0,
            spacing_multilayer_nm: None,
            drill_min_nm: 0,
            drill_min_nm_multilayer: None,
            drill_max_nm: 0,
            microvia_min_nm: None,
            microvia_max_nm: None,
            board_min_nm: [0, 0],
            board_max_nm: [0, 0],
            annular_nm: 0,
            annular_multilayer_nm: None,
            aspect_max: 0.0,
            mask_expansion_min_nm: 0,
            mask_expansion_max_nm: 0,
            silkscreen_width_nm: 0,
            silkscreen_clearance_nm: 0,
            mask_web_nm: 0,
            mask_trace_clearance_nm: 0,
            paste_wall_nm: 0,
            hole_spacing_nm: 0,
            sources: BTreeMap::new(),
        }
    }

    /// Reads and validates a profile from an explicit JSON file.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::Profile`] when the file cannot be read or decoded,
    /// and the error from [`Profile::validate`] when a limit is impossible.
    pub fn read(path: &Path) -> Result<Self, DfmError> {
        let text = std::fs::read_to_string(path).map_err(|error| {
            DfmError::Profile(format!("cannot read `{}`: {error}", path.display()))
        })?;
        let profile: Self = etcharion_model::json::from_str(&text)
            .map_err(|error| DfmError::Profile(format!("{}: {error}", path.display())))?;
        profile.validate()?;
        Ok(profile)
    }

    /// Whether any limit is set, and therefore whether DFM can check anything.
    #[must_use]
    pub fn checks_anything(&self) -> bool {
        [
            self.trace_width_nm,
            self.trace_width_multilayer_nm.unwrap_or(0),
            self.copper_to_edge_nm,
            self.spacing_nm,
            self.spacing_multilayer_nm.unwrap_or(0),
            self.drill_min_nm,
            self.drill_min_nm_multilayer.unwrap_or(0),
            self.drill_max_nm,
            self.microvia_min_nm.unwrap_or(0),
            self.microvia_max_nm.unwrap_or(0),
            self.board_min_nm[0],
            self.board_min_nm[1],
            self.board_max_nm[0],
            self.board_max_nm[1],
            self.annular_nm,
            self.annular_multilayer_nm.unwrap_or(0),
            self.mask_expansion_min_nm,
            self.mask_expansion_max_nm,
            self.silkscreen_width_nm,
            self.silkscreen_clearance_nm,
            self.mask_web_nm,
            self.mask_trace_clearance_nm,
            self.paste_wall_nm,
            self.hole_spacing_nm,
        ]
        .into_iter()
        .any(|value| value != 0)
            || self.aspect_max > 0.0
    }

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

    /// Checks the limits a constructor cannot: no length may be negative, the
    /// aspect ratio must be finite, and the IPC class is 1, 2 or 3.
    ///
    /// Zero is legal everywhere: a zero limit means the rule is switched off,
    /// which is how a profile leaves a parameter its template does not publish.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::Invalid`] naming the key and the value.
    pub fn validate(&self) -> Result<(), DfmError> {
        if !(1..=3).contains(&self.ipc_class) {
            return Err(DfmError::Invalid {
                key: "ipc_class",
                value: self.ipc_class.to_string(),
                reason: "an IPC class is one of 1, 2 or 3",
            });
        }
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Profile {
        let mut profile = Profile::empty("sample", "Sample");
        profile.trace_width_nm = 150_000;
        profile.drill_max_nm = 5_000_000;
        profile.ipc_class = 3;
        profile
    }

    #[test]
    fn a_profile_serialises_and_reads_back() {
        let profile = sample();
        let text = serde_json::to_string_pretty(&profile).expect("serialise");
        let back: Profile = serde_json::from_str(&text).expect("deserialise");
        assert_eq!(back.id, profile.id);
        assert_eq!(back.trace_width_nm, profile.trace_width_nm);
        assert_eq!(back.drill_max_nm, profile.drill_max_nm);
        assert_eq!(back.ipc_class, 3);
    }

    #[test]
    fn a_negative_limit_is_refused_with_its_key_and_value() {
        let mut profile = sample();
        profile.trace_width_nm = -5;
        let error = profile.validate().expect_err("a negative width");
        let text = error.to_string();
        assert!(text.contains("trace_width_nm"), "{text}");
        assert!(text.contains("-5"), "{text}");
    }

    #[test]
    fn a_zero_limit_still_means_the_check_is_off() {
        let mut profile = sample();
        profile.mask_expansion_min_nm = 0;
        profile.validate().expect("zero is legal");
    }

    #[test]
    fn the_default_ipc_class_is_two() {
        let text = r#"{
            "id": "x", "name": "x",
            "trace_width_nm": 0, "copper_to_edge_nm": 0,
            "drill_min_nm": 0, "drill_max_nm": 0,
            "board_min_nm": [0, 0], "board_max_nm": [0, 0]
        }"#;
        let profile: Profile = serde_json::from_str(text).expect("deserialise");
        assert_eq!(profile.ipc_class, 2);
    }

    #[test]
    fn an_ipc_class_outside_the_range_is_refused_with_the_range() {
        for class in [0, 4] {
            let mut profile = sample();
            profile.ipc_class = class;
            let text = profile
                .validate()
                .expect_err("outside the range")
                .to_string();
            assert!(text.contains("ipc_class"), "{text}");
            assert!(text.contains('1') && text.contains('3'), "{text}");
        }
    }

    #[test]
    fn an_empty_profile_checks_nothing() {
        assert!(!Profile::empty("empty", "Empty").checks_anything());
    }
}
