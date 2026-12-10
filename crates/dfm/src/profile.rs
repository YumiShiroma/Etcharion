//! Fabrication limits: one JSON document per user.
//!
//! A profile is data, not code. Process limits that a fabricator quotes per
//! layer count are stored twice and resolved once, in [`Profile::resolve`],
//! from the board itself; the annular ring is picked per copper layer by its
//! rule instead. No profile ships with the program: a fresh install has none,
//! and the first one is created from a fabricator's published capability table.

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
        /// Board type the template described, when it named one.
        #[serde(default)]
        board_type: Option<crate::BoardType>,
        /// Service level, such as `basic`.
        level: String,
        /// Copper foil thickness that was selected, when the row varies by it.
        #[serde(default)]
        foil_um: Option<u16>,
    },
    /// Filled from an IPC standard because the template does not publish it.
    Ipc {
        /// Standard and edition, such as `IPC-7525B`.
        standard: String,
        /// IPC performance class the profile carries when it was filled.
        class: u8,
        /// What in the standard the number is, such as `area ratio`.
        note: String,
    },
    /// Changed by the user after the profile was created.
    Manual,
    /// Copied from a fabricator's design guideline rather than a capability
    /// table or an IPC standard.
    Guideline {
        /// Fabricator or document the number comes from, such as `NCAB`.
        source: String,
        /// IPC performance class the guideline's column is for.
        class: u8,
    },
}

/// Coating condition a conductor spacing limit is read for.
///
/// The names are IPC-2221B Table 6-1's columns: `B1` is inner copper, `B2` is
/// external copper with no coating, and `B4` is external copper under permanent
/// coating such as solder mask. A board is normally covered by mask, so `B4` is
/// the default; the spacing rule still moves an outer gap to `B2` when a mask
/// opening leaves it exposed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ConductorCondition {
    /// Inner copper.
    B1,
    /// External copper, uncoated.
    B2,
    /// External copper under permanent coating.
    #[default]
    B4,
}

/// Why a parameter is not checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotChecked {
    /// The profile leaves it unset, so its rule stays quiet.
    Unset,
    /// The canonical model carries no text size or stroke width.
    NoTextMetrics,
    /// The standard states a ratio; the profile field is a wall width.
    RatioNotWall,
    /// The fabricator sets it; it is not an IPC class value.
    Fabricator,
}

/// One fabrication limit set.
///
/// Deserialisation goes through [`ProfileWire`] so a missing
/// `dielectric_min_nm` can be derived from `ipc_class`: a plain field default
/// cannot see another field, and a class-1 profile must stay unchecked.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(from = "ProfileWire")]
pub struct Profile {
    /// Identifier, used by the profile store.
    pub id: String,
    /// Human name.
    pub name: String,
    /// IPC performance class the limits are meant for: 1, 2 or 3.
    #[serde(default = "default_ipc_class")]
    pub ipc_class: u8,
    /// Highest peak voltage between conductors on the board, in volts.
    ///
    /// Zero is the unset value: the profile-level spacing is the only limit.
    /// The canonical model has no voltage on a net, so one number stands for
    /// the whole board and the strictest applicable column is used.
    #[serde(default)]
    pub voltage_v: f64,
    /// Coating condition the voltage spacing limit is read for.
    ///
    /// Inner copper always uses `B1` and an outer gap exposed by a mask opening
    /// uses `B2`, whatever this field says; `B2` declares the whole board bare.
    #[serde(default)]
    pub conductor_condition: ConductorCondition,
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
    /// Minimum dielectric thickness between two copper layers after lamination.
    ///
    /// Zero is "not checked". A missing field takes the IPC class default:
    /// 0.065 mm for class 2 and 3, zero for class 1. A drawing first released
    /// before 2024 keeps the older 0.090 mm unless the user raises this field.
    #[serde(default)]
    pub dielectric_min_nm: i64,
    /// Minimum capture land of a microvia, the pad on the outermost layer.
    ///
    /// Zero is "not checked". The value is one fabricator's guideline (NCAB),
    /// not an IPC number; a hand edit or a template row records that.
    #[serde(default)]
    pub microvia_capture_min_nm: i64,
    /// Minimum target land of a microvia, the pad on the innermost layer.
    #[serde(default)]
    pub microvia_target_min_nm: i64,
    /// Smallest finished microvia drill in the fabricator's guideline.
    #[serde(default)]
    pub microvia_diameter_min_nm: i64,
    /// Largest finished microvia drill in the fabricator's guideline.
    #[serde(default)]
    pub microvia_diameter_max_nm: i64,
    /// Smallest board, as width and height.
    pub board_min_nm: [i64; 2],
    /// Largest board, as width and height.
    pub board_max_nm: [i64; 2],
    /// Minimum annular ring on a one- or two-layer board.
    #[serde(default)]
    pub annular_nm: i64,
    /// Minimum annular ring around a via; zero uses `annular_nm`.
    #[serde(default)]
    pub annular_via_nm: i64,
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
    /// Minimum paste area ratio, opening area divided by wall area.
    #[serde(default)]
    pub paste_area_ratio_min: f32,
    /// Stencil thickness the area ratio is measured against, from the stencil
    /// settings. Zero when the caller does not know it.
    #[serde(default)]
    pub stencil_thickness_nm: i64,
    /// Largest dielectric depth divided by microvia diameter.
    #[serde(default)]
    pub microvia_aspect_max: f32,
    /// Minimum copper web between two drilled holes.
    #[serde(default)]
    pub hole_spacing_nm: i64,
    /// Smallest via drill.
    #[serde(default)]
    pub via_min_nm: i64,
    /// Largest via drill.
    #[serde(default)]
    pub via_max_nm: i64,
    /// Copper clearance to a plated hole on an inner layer.
    #[serde(default)]
    pub pth_clearance_inner_nm: i64,
    /// Copper clearance to a non-plated hole on any layer.
    #[serde(default)]
    pub npth_clearance_nm: i64,
    /// Minimum silkscreen text height. No rule can fire: the model has no text
    /// size, so the field stays unset.
    #[serde(default)]
    pub silk_text_height_nm: i64,
    /// Minimum silkscreen text stroke. Unset for the same reason.
    #[serde(default)]
    pub silk_text_stroke_nm: i64,
    /// Minimum mask opening for text on laminate. Unset: no text metrics.
    #[serde(default)]
    pub mask_text_laminate_nm: i64,
    /// Minimum mask opening for text on copper. Unset: no text metrics.
    #[serde(default)]
    pub mask_text_copper_nm: i64,
    /// Copper clearance to the board edge when the job is scored.
    #[serde(default)]
    pub scored_edge_clearance_nm: i64,
    /// Where each value came from, keyed by the field name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, ValueSource>,
}

/// The wire form of [`Profile`], kept in step with it field by field.
///
/// The only difference is `dielectric_min_nm`: it is optional here so a
/// missing key can be told apart from an explicit zero and resolved from the
/// class once the whole document is read.
#[derive(Deserialize)]
struct ProfileWire {
    id: String,
    name: String,
    #[serde(default = "default_ipc_class")]
    ipc_class: u8,
    #[serde(default)]
    voltage_v: f64,
    #[serde(default)]
    conductor_condition: ConductorCondition,
    trace_width_nm: i64,
    #[serde(default)]
    trace_width_multilayer_nm: Option<i64>,
    copper_to_edge_nm: i64,
    #[serde(default)]
    spacing_nm: i64,
    #[serde(default)]
    spacing_multilayer_nm: Option<i64>,
    drill_min_nm: i64,
    #[serde(default)]
    drill_min_nm_multilayer: Option<i64>,
    drill_max_nm: i64,
    #[serde(default)]
    microvia_min_nm: Option<i64>,
    #[serde(default)]
    microvia_max_nm: Option<i64>,
    #[serde(default)]
    dielectric_min_nm: Option<i64>,
    #[serde(default)]
    microvia_capture_min_nm: i64,
    #[serde(default)]
    microvia_target_min_nm: i64,
    #[serde(default)]
    microvia_diameter_min_nm: i64,
    #[serde(default)]
    microvia_diameter_max_nm: i64,
    board_min_nm: [i64; 2],
    board_max_nm: [i64; 2],
    #[serde(default)]
    annular_nm: i64,
    #[serde(default)]
    annular_via_nm: i64,
    #[serde(default)]
    annular_multilayer_nm: Option<i64>,
    #[serde(default)]
    aspect_max: f32,
    #[serde(default)]
    mask_expansion_min_nm: i64,
    #[serde(default)]
    mask_expansion_max_nm: i64,
    #[serde(default)]
    silkscreen_width_nm: i64,
    #[serde(default)]
    silkscreen_clearance_nm: i64,
    #[serde(default)]
    mask_web_nm: i64,
    #[serde(default)]
    mask_trace_clearance_nm: i64,
    #[serde(default)]
    paste_wall_nm: i64,
    #[serde(default)]
    paste_area_ratio_min: f32,
    #[serde(default)]
    stencil_thickness_nm: i64,
    #[serde(default)]
    microvia_aspect_max: f32,
    #[serde(default)]
    hole_spacing_nm: i64,
    #[serde(default)]
    via_min_nm: i64,
    #[serde(default)]
    via_max_nm: i64,
    #[serde(default)]
    pth_clearance_inner_nm: i64,
    #[serde(default)]
    npth_clearance_nm: i64,
    #[serde(default)]
    silk_text_height_nm: i64,
    #[serde(default)]
    silk_text_stroke_nm: i64,
    #[serde(default)]
    mask_text_laminate_nm: i64,
    #[serde(default)]
    mask_text_copper_nm: i64,
    #[serde(default)]
    scored_edge_clearance_nm: i64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    sources: BTreeMap<String, ValueSource>,
}

impl From<ProfileWire> for Profile {
    fn from(wire: ProfileWire) -> Self {
        let dielectric_min_nm = wire
            .dielectric_min_nm
            .unwrap_or_else(|| default_dielectric_min_nm(wire.ipc_class));
        Self {
            id: wire.id,
            name: wire.name,
            ipc_class: wire.ipc_class,
            voltage_v: wire.voltage_v,
            conductor_condition: wire.conductor_condition,
            trace_width_nm: wire.trace_width_nm,
            trace_width_multilayer_nm: wire.trace_width_multilayer_nm,
            copper_to_edge_nm: wire.copper_to_edge_nm,
            spacing_nm: wire.spacing_nm,
            spacing_multilayer_nm: wire.spacing_multilayer_nm,
            drill_min_nm: wire.drill_min_nm,
            drill_min_nm_multilayer: wire.drill_min_nm_multilayer,
            drill_max_nm: wire.drill_max_nm,
            microvia_min_nm: wire.microvia_min_nm,
            microvia_max_nm: wire.microvia_max_nm,
            dielectric_min_nm,
            microvia_capture_min_nm: wire.microvia_capture_min_nm,
            microvia_target_min_nm: wire.microvia_target_min_nm,
            microvia_diameter_min_nm: wire.microvia_diameter_min_nm,
            microvia_diameter_max_nm: wire.microvia_diameter_max_nm,
            board_min_nm: wire.board_min_nm,
            board_max_nm: wire.board_max_nm,
            annular_nm: wire.annular_nm,
            annular_via_nm: wire.annular_via_nm,
            annular_multilayer_nm: wire.annular_multilayer_nm,
            aspect_max: wire.aspect_max,
            mask_expansion_min_nm: wire.mask_expansion_min_nm,
            mask_expansion_max_nm: wire.mask_expansion_max_nm,
            silkscreen_width_nm: wire.silkscreen_width_nm,
            silkscreen_clearance_nm: wire.silkscreen_clearance_nm,
            mask_web_nm: wire.mask_web_nm,
            mask_trace_clearance_nm: wire.mask_trace_clearance_nm,
            paste_wall_nm: wire.paste_wall_nm,
            paste_area_ratio_min: wire.paste_area_ratio_min,
            stencil_thickness_nm: wire.stencil_thickness_nm,
            microvia_aspect_max: wire.microvia_aspect_max,
            hole_spacing_nm: wire.hole_spacing_nm,
            via_min_nm: wire.via_min_nm,
            via_max_nm: wire.via_max_nm,
            pth_clearance_inner_nm: wire.pth_clearance_inner_nm,
            npth_clearance_nm: wire.npth_clearance_nm,
            silk_text_height_nm: wire.silk_text_height_nm,
            silk_text_stroke_nm: wire.silk_text_stroke_nm,
            mask_text_laminate_nm: wire.mask_text_laminate_nm,
            mask_text_copper_nm: wire.mask_text_copper_nm,
            scored_edge_clearance_nm: wire.scored_edge_clearance_nm,
            sources: wire.sources,
        }
    }
}

fn default_ipc_class() -> u8 {
    2
}

/// The IPC-6012F press-out dielectric floor for a class, or zero.
///
/// Class 2 and 3 get 0.065 mm; class 1 is left unchecked. The older 0.090 mm
/// applies to drawings first released before 2024 and is not derived: the
/// user raises the field when the drawing says so.
fn default_dielectric_min_nm(class: u8) -> i64 {
    if matches!(class, 2 | 3) { 65_000 } else { 0 }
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
            voltage_v: 0.0,
            conductor_condition: ConductorCondition::default(),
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
            dielectric_min_nm: 0,
            microvia_capture_min_nm: 0,
            microvia_target_min_nm: 0,
            microvia_diameter_min_nm: 0,
            microvia_diameter_max_nm: 0,
            board_min_nm: [0, 0],
            board_max_nm: [0, 0],
            annular_nm: 0,
            annular_via_nm: 0,
            annular_multilayer_nm: None,
            aspect_max: 0.0,
            mask_expansion_min_nm: 0,
            mask_expansion_max_nm: 0,
            silkscreen_width_nm: 0,
            silkscreen_clearance_nm: 0,
            mask_web_nm: 0,
            mask_trace_clearance_nm: 0,
            paste_wall_nm: 0,
            paste_area_ratio_min: 0.0,
            stencil_thickness_nm: 0,
            microvia_aspect_max: 0.0,
            hole_spacing_nm: 0,
            via_min_nm: 0,
            via_max_nm: 0,
            pth_clearance_inner_nm: 0,
            npth_clearance_nm: 0,
            silk_text_height_nm: 0,
            silk_text_stroke_nm: 0,
            mask_text_laminate_nm: 0,
            mask_text_copper_nm: 0,
            scored_edge_clearance_nm: 0,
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
            self.dielectric_min_nm,
            self.microvia_capture_min_nm,
            self.microvia_target_min_nm,
            self.microvia_diameter_min_nm,
            self.microvia_diameter_max_nm,
            self.board_min_nm[0],
            self.board_min_nm[1],
            self.board_max_nm[0],
            self.board_max_nm[1],
            self.annular_nm,
            self.annular_via_nm,
            self.annular_multilayer_nm.unwrap_or(0),
            self.mask_expansion_min_nm,
            self.mask_expansion_max_nm,
            self.silkscreen_width_nm,
            self.silkscreen_clearance_nm,
            self.mask_web_nm,
            self.mask_trace_clearance_nm,
            self.paste_wall_nm,
            self.hole_spacing_nm,
            self.via_min_nm,
            self.via_max_nm,
            self.pth_clearance_inner_nm,
            self.npth_clearance_nm,
            self.silk_text_height_nm,
            self.silk_text_stroke_nm,
            self.mask_text_laminate_nm,
            self.mask_text_copper_nm,
            self.scored_edge_clearance_nm,
        ]
        .into_iter()
        .any(|value| value != 0)
            || self.aspect_max > 0.0
            || self.paste_area_ratio_min > 0.0
            || self.microvia_aspect_max > 0.0
            || self.voltage_v > 0.0
    }

    /// The same profile with the layer-count variants resolved for `board`.
    ///
    /// A fabricator quotes tighter process limits once a board has inner
    /// layers, so the rule code reads one number per limit and this function
    /// picks it. The choice is made from the board, not from a command-line
    /// flag: a flag can disagree with the geometry it is describing. The
    /// annular ring is not resolved here: external and internal rings have
    /// their own limits, and the rule picks one per copper layer.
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
            if let Some(minimum) = self.drill_min_nm_multilayer {
                profile.drill_min_nm = minimum;
            }
        }
        profile
    }

    /// The template, level and foil the profile was created from.
    ///
    /// Read from the recorded sources rather than from a separate header, so a
    /// value moved by hand cannot leave a stale origin behind.
    #[must_use]
    pub fn template_origin(&self) -> Option<(String, String, Option<u16>)> {
        self.sources.values().find_map(|source| match source {
            ValueSource::Template {
                template,
                level,
                foil_um,
                ..
            } => Some((template.clone(), level.clone(), *foil_um)),
            ValueSource::Ipc { .. } | ValueSource::Manual | ValueSource::Guideline { .. } => None,
        })
    }

    /// A short label for where one value came from, for a finding message.
    #[must_use]
    pub fn source_text(&self, field: &str) -> String {
        match self.sources.get(field) {
            Some(ValueSource::Template {
                template,
                board_type,
                level,
                foil_um,
            }) => {
                let board = board_type.map_or_else(String::new, |kind| format!(", {}", kind.id()));
                let foil = foil_um.map_or_else(String::new, |foil| format!(", foil {foil} µm"));
                format!("template {template}{board}, level {level}{foil}")
            }
            Some(ValueSource::Ipc {
                standard,
                class,
                note,
            }) => {
                format!("{standard}, {note}, class {class} (secondary)")
            }
            Some(ValueSource::Guideline { source, class }) => {
                format!("{source}, class {class}")
            }
            Some(ValueSource::Manual) => "manual".to_owned(),
            None => "unset".to_owned(),
        }
    }

    /// Whether one field carries a value.
    #[must_use]
    pub fn field_is_set(&self, field: &str) -> bool {
        match field {
            "trace_width_nm" => self.trace_width_nm != 0,
            "trace_width_multilayer_nm" => self.trace_width_multilayer_nm.unwrap_or(0) != 0,
            "spacing_nm" => self.spacing_nm != 0,
            "spacing_multilayer_nm" => self.spacing_multilayer_nm.unwrap_or(0) != 0,
            "copper_to_edge_nm" => self.copper_to_edge_nm != 0,
            "drill_min_nm" => self.drill_min_nm != 0,
            "drill_min_nm_multilayer" => self.drill_min_nm_multilayer.unwrap_or(0) != 0,
            "drill_max_nm" => self.drill_max_nm != 0,
            "microvia_min_nm" => self.microvia_min_nm.unwrap_or(0) != 0,
            "microvia_max_nm" => self.microvia_max_nm.unwrap_or(0) != 0,
            "dielectric_min_nm" => self.dielectric_min_nm != 0,
            "microvia_capture_min_nm" => self.microvia_capture_min_nm != 0,
            "microvia_target_min_nm" => self.microvia_target_min_nm != 0,
            "microvia_diameter_min_nm" => self.microvia_diameter_min_nm != 0,
            "microvia_diameter_max_nm" => self.microvia_diameter_max_nm != 0,
            "board_min_nm" => self.board_min_nm.iter().any(|value| *value != 0),
            "board_max_nm" => self.board_max_nm.iter().any(|value| *value != 0),
            "annular_nm" => self.annular_nm != 0,
            "annular_via_nm" => self.annular_via_nm != 0,
            "annular_multilayer_nm" => self.annular_multilayer_nm.unwrap_or(0) != 0,
            "aspect_max" => self.aspect_max > 0.0,
            "mask_expansion_min_nm" => self.mask_expansion_min_nm != 0,
            "mask_expansion_max_nm" => self.mask_expansion_max_nm != 0,
            "silkscreen_width_nm" => self.silkscreen_width_nm != 0,
            "silkscreen_clearance_nm" => self.silkscreen_clearance_nm != 0,
            "mask_web_nm" => self.mask_web_nm != 0,
            "mask_trace_clearance_nm" => self.mask_trace_clearance_nm != 0,
            "paste_wall_nm" => self.paste_wall_nm != 0,
            "paste_area_ratio_min" => self.paste_area_ratio_min > 0.0,
            "microvia_aspect_max" => self.microvia_aspect_max > 0.0,
            "hole_spacing_nm" => self.hole_spacing_nm != 0,
            "via_min_nm" => self.via_min_nm != 0,
            "via_max_nm" => self.via_max_nm != 0,
            "pth_clearance_inner_nm" => self.pth_clearance_inner_nm != 0,
            "npth_clearance_nm" => self.npth_clearance_nm != 0,
            "silk_text_height_nm" => self.silk_text_height_nm != 0,
            "silk_text_stroke_nm" => self.silk_text_stroke_nm != 0,
            "mask_text_laminate_nm" => self.mask_text_laminate_nm != 0,
            "mask_text_copper_nm" => self.mask_text_copper_nm != 0,
            "scored_edge_clearance_nm" => self.scored_edge_clearance_nm != 0,
            "voltage_v" => self.voltage_v > 0.0,
            "conductor_condition" => true,
            _ => false,
        }
    }

    /// Why a parameter is not checked, or `None` when it is.
    ///
    /// Four parameters publish a value in the template but have no rule: the
    /// canonical model stores strokes, not text, so it cannot tell a 0.8 mm
    /// designator from a 1.2 mm one. They are reported as not checked instead of
    /// passing silently.
    #[must_use]
    pub fn not_checked_reason(&self, field: &str) -> Option<NotChecked> {
        match field {
            "silk_text_height_nm"
            | "silk_text_stroke_nm"
            | "mask_text_laminate_nm"
            | "mask_text_copper_nm" => Some(NotChecked::NoTextMetrics),
            "paste_wall_nm" if !self.field_is_set(field) => Some(NotChecked::RatioNotWall),
            "board_min_nm" | "board_max_nm" if !self.field_is_set(field) => {
                Some(NotChecked::Fabricator)
            }
            _ if !self.field_is_set(field) => Some(NotChecked::Unset),
            _ => None,
        }
    }

    /// Every parameter without a check, with the reason.
    #[must_use]
    pub fn not_checked(&self) -> Vec<(&'static str, NotChecked)> {
        const FIELDS: [&str; 39] = [
            "trace_width_nm",
            "trace_width_multilayer_nm",
            "spacing_nm",
            "spacing_multilayer_nm",
            "copper_to_edge_nm",
            "drill_min_nm",
            "drill_min_nm_multilayer",
            "drill_max_nm",
            "microvia_min_nm",
            "microvia_max_nm",
            "dielectric_min_nm",
            "microvia_capture_min_nm",
            "microvia_target_min_nm",
            "microvia_diameter_min_nm",
            "microvia_diameter_max_nm",
            "board_min_nm",
            "board_max_nm",
            "annular_nm",
            "annular_via_nm",
            "annular_multilayer_nm",
            "aspect_max",
            "mask_expansion_min_nm",
            "mask_expansion_max_nm",
            "silkscreen_width_nm",
            "silkscreen_clearance_nm",
            "mask_web_nm",
            "mask_trace_clearance_nm",
            "paste_wall_nm",
            "paste_area_ratio_min",
            "microvia_aspect_max",
            "hole_spacing_nm",
            "via_min_nm",
            "via_max_nm",
            "pth_clearance_inner_nm",
            "npth_clearance_nm",
            "silk_text_height_nm",
            "silk_text_stroke_nm",
            "mask_text_laminate_nm",
            "mask_text_copper_nm",
        ];
        FIELDS
            .into_iter()
            .filter_map(|field| self.not_checked_reason(field).map(|reason| (field, reason)))
            .collect()
    }

    /// Fills the parameters the template does not publish from the IPC
    /// standards this build can cite.
    ///
    /// A field that already carries a value keeps it: a template row and a
    /// manual edit both win over the fallback, which is how Rezonit's larger
    /// annular ring survives the IPC-6012 floor.
    pub fn apply_ipc(&mut self) {
        for fallback in crate::ipc::fallbacks(self.ipc_class) {
            if self.field_is_set(fallback.field) || self.sources.contains_key(fallback.field) {
                continue;
            }
            self.set_ipc(&fallback);
        }
    }

    /// Re-fills the IPC-sourced parameters after the class changed.
    ///
    /// Only a value whose source is [`ValueSource::Ipc`] is rewritten, and a
    /// fallback that no longer exists at the new class is cleared rather than
    /// left behind. A manual edit and a template row are untouched, and a field
    /// left unset stays unset: an old profile gains the fallbacks when it is
    /// re-created from the template, not by having its class touched.
    pub fn refill_ipc(&mut self) {
        const IPC_FIELDS: [&str; 5] = [
            "paste_area_ratio_min",
            "microvia_aspect_max",
            "dielectric_min_nm",
            "annular_nm",
            "annular_multilayer_nm",
        ];
        let values = crate::ipc::fallbacks(self.ipc_class);
        for field in IPC_FIELDS {
            if !matches!(self.sources.get(field), Some(ValueSource::Ipc { .. })) {
                continue;
            }
            match values.iter().find(|item| item.field == field) {
                Some(fallback) => self.set_ipc(fallback),
                None => {
                    clear_ipc_field(self, field);
                    self.sources.remove(field);
                }
            }
        }
    }

    fn set_ipc(&mut self, fallback: &crate::ipc::Fallback) {
        match fallback.value {
            crate::ipc::Value::Length(value) => set_optional_length(self, fallback.field, value),
            crate::ipc::Value::Ratio(value) => match fallback.field {
                "paste_area_ratio_min" => self.paste_area_ratio_min = value,
                "microvia_aspect_max" => self.microvia_aspect_max = value,
                _ => {}
            },
        }
        self.sources.insert(
            fallback.field.to_owned(),
            ValueSource::Ipc {
                standard: fallback.standard.to_owned(),
                class: self.ipc_class,
                note: fallback.note.to_owned(),
            },
        );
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
        if !self.voltage_v.is_finite() || self.voltage_v < 0.0 {
            return Err(DfmError::Invalid {
                key: "voltage_v",
                value: self.voltage_v.to_string(),
                reason: "a voltage must be finite and not negative",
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
            ("via_min_nm", self.via_min_nm),
            ("via_max_nm", self.via_max_nm),
            ("pth_clearance_inner_nm", self.pth_clearance_inner_nm),
            ("npth_clearance_nm", self.npth_clearance_nm),
            ("silk_text_height_nm", self.silk_text_height_nm),
            ("silk_text_stroke_nm", self.silk_text_stroke_nm),
            ("mask_text_laminate_nm", self.mask_text_laminate_nm),
            ("mask_text_copper_nm", self.mask_text_copper_nm),
            ("scored_edge_clearance_nm", self.scored_edge_clearance_nm),
            ("stencil_thickness_nm", self.stencil_thickness_nm),
            ("dielectric_min_nm", self.dielectric_min_nm),
            ("microvia_capture_min_nm", self.microvia_capture_min_nm),
            ("microvia_target_min_nm", self.microvia_target_min_nm),
            ("microvia_diameter_min_nm", self.microvia_diameter_min_nm),
            ("microvia_diameter_max_nm", self.microvia_diameter_max_nm),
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
        for (key, value) in [
            ("aspect_max", self.aspect_max),
            ("paste_area_ratio_min", self.paste_area_ratio_min),
            ("microvia_aspect_max", self.microvia_aspect_max),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(DfmError::Invalid {
                    key,
                    value: value.to_string(),
                    reason: "a ratio must be finite and not negative",
                });
            }
        }
        Ok(())
    }
}

/// Writes one optional length by name, for the IPC fallbacks.
fn set_optional_length(profile: &mut Profile, field: &str, value: i64) {
    match field {
        "annular_nm" => profile.annular_nm = value,
        "annular_multilayer_nm" => profile.annular_multilayer_nm = Some(value),
        "microvia_min_nm" => profile.microvia_min_nm = Some(value),
        "microvia_max_nm" => profile.microvia_max_nm = Some(value),
        "dielectric_min_nm" => profile.dielectric_min_nm = value,
        "paste_wall_nm" => profile.paste_wall_nm = value,
        _ => {}
    }
}

/// Clears a field the new class no longer fills.
fn clear_ipc_field(profile: &mut Profile, field: &str) {
    match field {
        "annular_nm" => profile.annular_nm = 0,
        "annular_multilayer_nm" => profile.annular_multilayer_nm = None,
        "paste_area_ratio_min" => profile.paste_area_ratio_min = 0.0,
        "microvia_aspect_max" => profile.microvia_aspect_max = 0.0,
        "dielectric_min_nm" => profile.dielectric_min_nm = 0,
        _ => {}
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
