//! Fabricator capability tables and the profiles created from them.
//!
//! A template is what a fabricator publishes: one row per parameter, with a
//! value for each service level and, where the sheet splits it, for each copper
//! foil thickness. A template is not a profile. Nothing is selected or checked
//! until a user creates a profile from it, and that profile is theirs to edit.
//!
//! Every value copied out of a row records the template, level and foil it came
//! from. A parameter the template does not publish stays empty: the engine has
//! no number to use, and the window says so instead of filling a guess.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::DfmError;
use crate::profile::{Profile, ValueSource};

/// The three service levels every template row carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// The general-purpose process.
    #[default]
    Basic,
    /// The fine-line process.
    Advanced,
    /// The tightest published process.
    Extreme,
}

impl Level {
    /// Every level, in the order the sheet prints them.
    pub const ALL: [Self; 3] = [Self::Basic, Self::Advanced, Self::Extreme];

    /// Stable identifier used in a stored source.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Advanced => "advanced",
            Self::Extreme => "extreme",
        }
    }

    /// Index into a row's three values.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::Basic => 0,
            Self::Advanced => 1,
            Self::Extreme => 2,
        }
    }

    /// The IPC class the wizard starts from at this level.
    ///
    /// The user changes it freely: the level says how fine the process is, the
    /// class says what reliability the product needs, and the two are not the
    /// same question.
    #[must_use]
    pub fn default_ipc_class(self) -> u8 {
        match self {
            Self::Basic | Self::Advanced => 2,
            Self::Extreme => 3,
        }
    }
}

/// The board type a capability table describes.
///
/// A fabricator usually publishes one table per type, and the limits differ
/// between them, so the type is a property of the table rather than a service
/// level. Older templates leave it absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BoardType {
    /// Rigid FR-4 and similar laminates.
    Rigid,
    /// Flexible polyimide or PET.
    Flex,
    /// A rigid board with flexible sections.
    RigidFlex,
    /// High-density interconnect with laser blind and buried vias.
    Hdi,
}

impl BoardType {
    /// Stable identifier used in a stored source.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Rigid => "rigid",
            Self::Flex => "flex",
            Self::RigidFlex => "rigid-flex",
            Self::Hdi => "hdi",
        }
    }

    /// The type a template id or file name names, when it names one.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "rigid" => Some(Self::Rigid),
            "flex" => Some(Self::Flex),
            "rigid-flex" => Some(Self::RigidFlex),
            "hdi" => Some(Self::Hdi),
            _ => None,
        }
    }
}

/// One row of a capability table.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TemplateRow {
    /// Stable parameter name, such as `trace_width`.
    pub parameter: String,
    /// The fabricator's own wording.
    pub label: String,
    /// `mm`, `µm` or `ratio`.
    pub unit: String,
    /// A qualification the sheet prints beside the row.
    #[serde(default)]
    pub note: String,
    /// Values by foil; a row that does not vary by foil has one entry without it.
    pub values: Vec<FoilValues>,
}

/// A row's values for one copper foil thickness.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FoilValues {
    /// Foil thickness in micrometres, or nothing when the row does not vary.
    #[serde(default)]
    pub foil_um: Option<u16>,
    /// One value per [`Level`], in the same order.
    pub levels: [Option<f64>; 3],
}

/// A fabricator's published capability table.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Template {
    /// Identifier, such as `rezonit`.
    pub id: String,
    /// The sheet's title.
    pub name: String,
    /// Where it was published.
    pub source: String,
    /// When it was retrieved.
    pub retrieved: String,
    /// What the table is and is not.
    pub note: String,
    /// Conditions that apply to a level, such as the thickness behind an aspect.
    pub level_note: String,
    /// The board type the table describes, when the fabricator names one.
    #[serde(default)]
    pub board_type: Option<BoardType>,
    /// Free-form caveats a row cannot carry, such as a bend radius.
    #[serde(default)]
    pub notes: String,
    /// One row per parameter. A table may leave every row out.
    #[serde(default)]
    pub rows: Vec<TemplateRow>,
}

/// The editor's fields a template row fills, with the multilayer mirror the
/// board rule reads for a multilayer job.
const MAPPINGS: [(&str, &str, Option<&str>); 20] = [
    (
        "trace_width_nm",
        "trace_width",
        Some("trace_width_multilayer_nm"),
    ),
    ("spacing_nm", "spacing", Some("spacing_multilayer_nm")),
    ("drill_min_nm", "pth_min", None),
    ("drill_max_nm", "half_hole_max", None),
    // A sheet that publishes a largest drill outright wins over the
    // half-hole maximum, which is only a proxy for it.
    ("drill_max_nm", "drill_max", None),
    ("annular_nm", "annular_pad", Some("annular_multilayer_nm")),
    ("annular_via_nm", "annular_via", None),
    ("copper_to_edge_nm", "routed_clearance", None),
    ("scored_edge_clearance_nm", "vscore_clearance", None),
    ("hole_spacing_nm", "hole_spacing", None),
    // The sheet publishes one mask allowance (0.025 mm). It is a
    // minimum: anything wider is a design choice, and an upper limit
    // the fabricator did not quote must stay unset rather than reject
    // every opening above the nominal.
    ("mask_expansion_min_nm", "mask_expansion", None),
    ("mask_web_nm", "mask_web", None),
    ("mask_trace_clearance_nm", "mask_trace_clearance", None),
    ("silkscreen_width_nm", "mark_line", None),
    ("silkscreen_clearance_nm", "text_mask_fr4", None),
    // A sheet that publishes pad-to-silkscreen clearance directly.
    ("silkscreen_clearance_nm", "silkscreen_clearance", None),
    ("via_min_nm", "via_diameter_min", None),
    ("via_max_nm", "via_diameter_max", None),
    ("pth_clearance_inner_nm", "pth_inner_clearance", None),
    ("npth_clearance_nm", "npth_clearance", None),
];

/// The microvia land and drill fields, filled from NCAB's guideline.
const GUIDELINE_MAPPINGS: [(&str, &str); 4] = [
    ("microvia_capture_min_nm", "microvia_capture_min"),
    ("microvia_target_min_nm", "microvia_target_min"),
    ("microvia_diameter_min_nm", "microvia_diameter_min"),
    ("microvia_diameter_max_nm", "microvia_diameter_max"),
];

/// What a fill wrote and what it left alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FillReport {
    /// Limits written from the template.
    pub filled: usize,
    /// Limits kept because the user set them by hand.
    pub manual_kept: usize,
}

impl Template {
    /// A template's two source kinds: its own rows and NCAB's guideline rows.
    fn sources(&self, level: Level, foil_um: u16, ipc_class: u8) -> (ValueSource, ValueSource) {
        (
            ValueSource::Template {
                template: self.id.clone(),
                board_type: self.board_type,
                level: level.id().to_owned(),
                foil_um: Some(foil_um),
            },
            ValueSource::Guideline {
                source: "NCAB".to_owned(),
                class: ipc_class,
            },
        )
    }

    /// One row in nanometres, at the selected level and foil.
    fn nanometres(&self, parameter: &str, level: Level, foil_um: u16) -> Option<i64> {
        self.value(parameter, level, foil_um)
            .map(|millimetres| (millimetres * 1_000_000.0).round() as i64)
    }

    /// Reads and validates a template from an explicit JSON file.
    ///
    /// A template is user data, not something the program ships: without a
    /// file there is no template. The document is the same one the import
    /// window copies beside the profile store.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::Template`] with the file, line or field when the
    /// document cannot be read, decoded or used.
    pub fn read(path: &Path) -> Result<Self, DfmError> {
        let text = etcharion_model::json::read_text(path)
            .map_err(|error| DfmError::Template(format!("{}: {error}", path.display())))?;
        Self::from_json(&text)
            .map_err(|error| DfmError::Template(format!("{}: {error}", path.display())))
    }

    /// Parses and validates a template from text.
    ///
    /// Unknown keys are ignored, as in a profile, so a newer table with an
    /// extra column still imports. A missing `rows` array is an empty table.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::Template`] naming the JSON line when the document
    /// is malformed, or the field when a value cannot be used.
    pub fn from_json(text: &str) -> Result<Self, DfmError> {
        let template: Self = etcharion_model::json::from_str(text)
            .map_err(|error| DfmError::Template(format!("{error}")))?;
        template.validate()?;
        Ok(template)
    }

    /// Creates a user profile from the table.
    ///
    /// Only the parameters this engine reads are filled. Every other row stays
    /// in the template for a later stage, and the profile leaves the matching
    /// field unset.
    #[must_use]
    pub fn create_profile(
        &self,
        id: impl Into<String>,
        name: impl Into<String>,
        level: Level,
        foil_um: u16,
        ipc_class: u8,
    ) -> Profile {
        let mut profile = Profile::empty(id, name);
        profile.ipc_class = ipc_class;
        let (source, guideline) = self.sources(level, foil_um, ipc_class);
        fn assign(
            profile: &mut Profile,
            template: &Template,
            field: &str,
            parameter: &str,
            level: Level,
            foil_um: u16,
            source: &ValueSource,
        ) -> Option<i64> {
            let value = template.nanometres(parameter, level, foil_um);
            if value.is_some() {
                profile.sources.insert(field.to_owned(), source.clone());
            }
            value
        }
        for (field, parameter, mirror) in MAPPINGS {
            let Some(value) = assign(
                &mut profile,
                self,
                field,
                parameter,
                level,
                foil_um,
                &source,
            ) else {
                continue;
            };
            set_field(&mut profile, field, value);
            if let Some(mirror) = mirror {
                set_field(&mut profile, mirror, value);
                profile.sources.insert(mirror.to_owned(), source.clone());
            }
        }
        // The microvia land and diameter rows are NCAB's design guideline, not
        // a capability table and not IPC. When a template carries them the
        // provenance says so; a hand edit later replaces it with `Manual`.
        for (field, parameter) in GUIDELINE_MAPPINGS {
            if let Some(value) = assign(
                &mut profile,
                self,
                field,
                parameter,
                level,
                foil_um,
                &guideline,
            ) {
                set_field(&mut profile, field, value);
            }
        }
        if let Some(aspect) = self.value("aspect", level, foil_um) {
            profile.aspect_max = aspect as f32;
            profile.sources.insert("aspect_max".to_owned(), source);
        }
        profile.apply_ipc();
        profile
    }

    /// Fills an existing profile from the table without overwriting a manual
    /// value.
    ///
    /// A limit is eligible when it is unset or when its source is the table
    /// that filled it before (including NCAB's guideline rows). A value typed
    /// by the user stays, and a value filled from an IPC standard also stays:
    /// the fill adds a fabricator's numbers, it does not undo another source.
    /// The profile's id, name and IPC class are not touched. Every written
    /// field records this template, level and foil.
    pub fn fill_profile(&self, profile: &mut Profile, level: Level, foil_um: u16) -> FillReport {
        use std::collections::BTreeSet;
        let (source, guideline) = self.sources(level, foil_um, profile.ipc_class);
        let mut written: BTreeSet<&'static str> = BTreeSet::new();
        let mut kept: BTreeSet<&'static str> = BTreeSet::new();
        let fill = |profile: &mut Profile,
                    field: &'static str,
                    parameter: &str,
                    source: &ValueSource,
                    written: &mut BTreeSet<&'static str>,
                    kept: &mut BTreeSet<&'static str>| {
            let Some(value) = self.nanometres(parameter, level, foil_um) else {
                return;
            };
            if fill_allowed(profile, field) {
                set_field(profile, field, value);
                profile.sources.insert(field.to_owned(), source.clone());
                written.insert(field);
            } else if keeps_manual(profile, field) {
                kept.insert(field);
            }
        };
        for (field, parameter, mirror) in MAPPINGS {
            fill(profile, field, parameter, &source, &mut written, &mut kept);
            if let Some(mirror) = mirror {
                fill(profile, mirror, parameter, &source, &mut written, &mut kept);
            }
        }
        for (field, parameter) in GUIDELINE_MAPPINGS {
            fill(
                profile,
                field,
                parameter,
                &guideline,
                &mut written,
                &mut kept,
            );
        }
        if let Some(aspect) = self.value("aspect", level, foil_um)
            && fill_allowed(profile, "aspect_max")
        {
            profile.aspect_max = aspect as f32;
            profile.sources.insert("aspect_max".to_owned(), source);
            written.insert("aspect_max");
        }
        FillReport {
            filled: written.len(),
            manual_kept: kept.len(),
        }
    }
}

/// Whether a fill may write this limit.
fn fill_allowed(profile: &Profile, field: &str) -> bool {
    match profile.sources.get(field) {
        Some(ValueSource::Manual | ValueSource::Ipc { .. }) => false,
        Some(ValueSource::Template { .. } | ValueSource::Guideline { .. }) => true,
        None => !profile.field_is_set(field),
    }
}

/// Whether a kept limit is one the user typed, rather than an older template.
fn keeps_manual(profile: &Profile, field: &str) -> bool {
    match profile.sources.get(field) {
        Some(ValueSource::Manual) => true,
        None => profile.field_is_set(field),
        Some(
            ValueSource::Template { .. } | ValueSource::Guideline { .. } | ValueSource::Ipc { .. },
        ) => false,
    }
}

impl Template {
    /// Checks that a template can be used to create a profile.
    ///
    /// Provenance is the point of a template, so a blank `source` is refused
    /// rather than imported without a traceable origin. A row may be absent
    /// entirely; a row that is present must name its parameter and unit and
    /// carry at least one usable level/foil value.
    ///
    /// # Errors
    ///
    /// Returns [`DfmError::Template`] naming the offending field.
    pub fn validate(&self) -> Result<(), DfmError> {
        if self.id.trim().is_empty() {
            return Err(field_error("`id`", "a template needs an identifier"));
        }
        if self.id.chars().any(|c| matches!(c, '/' | '\\' | '\0')) {
            return Err(field_error(
                "`id`",
                "an identifier is one file name, without a path separator",
            ));
        }
        if self.name.trim().is_empty() {
            return Err(field_error("`name`", "a template needs a name"));
        }
        if self.source.trim().is_empty() {
            return Err(field_error(
                "`source`",
                "a template must name where its numbers were published",
            ));
        }
        for (row_index, row) in self.rows.iter().enumerate() {
            let at = format!("rows[{row_index}]");
            if row.parameter.trim().is_empty() {
                return Err(field_error(
                    &format!("{at}.parameter"),
                    "a row needs a parameter name",
                ));
            }
            if !matches!(row.unit.as_str(), "mm" | "µm" | "um" | "ratio") {
                return Err(field_error(
                    &format!("{at}.unit"),
                    "a unit is one of mm, µm or ratio",
                ));
            }
            if row.values.is_empty() {
                return Err(field_error(
                    &format!("{at}.values"),
                    "a row needs at least one value entry",
                ));
            }
            let mut foils = std::collections::BTreeSet::new();
            for (value_index, values) in row.values.iter().enumerate() {
                let at = format!("{at}.values[{value_index}]");
                if let Some(foil) = values.foil_um {
                    if foil == 0 {
                        return Err(field_error(
                            &format!("{at}.foil_um"),
                            "a foil thickness is positive micrometres",
                        ));
                    }
                    if !foils.insert(foil) {
                        return Err(field_error(
                            &format!("{at}.foil_um"),
                            "a row lists the same foil twice",
                        ));
                    }
                }
                for (level_index, value) in values.levels.iter().enumerate() {
                    if let Some(value) = value
                        && (!value.is_finite() || *value < 0.0)
                    {
                        return Err(field_error(
                            &format!("{at}.levels[{level_index}]"),
                            "a level value is finite and not negative",
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether any row varies by copper foil.
    #[must_use]
    pub fn varies_by_foil(&self) -> bool {
        self.rows
            .iter()
            .any(|row| row.values.iter().any(|values| values.foil_um.is_some()))
    }

    /// Copper foil thicknesses published, ascending and unique.
    #[must_use]
    pub fn foils(&self) -> Vec<u16> {
        let mut foils: Vec<u16> = self
            .rows
            .iter()
            .flat_map(|row| row.values.iter().filter_map(|values| values.foil_um))
            .collect();
        foils.sort_unstable();
        foils.dedup();
        foils
    }

    /// The levels this table publishes at least one value for.
    ///
    /// A table that sells one service returns one level, so the window shows
    /// one chip instead of three empty columns. An empty table still offers
    /// `basic`, because a profile has to start somewhere.
    #[must_use]
    pub fn levels(&self) -> Vec<Level> {
        let levels: Vec<Level> = Level::ALL
            .into_iter()
            .filter(|level| {
                self.rows.iter().any(|row| {
                    row.values
                        .iter()
                        .any(|values| values.levels[level.index()].is_some())
                })
            })
            .collect();
        if levels.is_empty() {
            vec![Level::Basic]
        } else {
            levels
        }
    }

    /// One row by parameter name.
    #[must_use]
    pub fn row(&self, parameter: &str) -> Option<&TemplateRow> {
        self.rows.iter().find(|row| row.parameter == parameter)
    }

    /// A value for a parameter, level and foil.
    ///
    /// A row that varies by foil is searched for that foil first; when the foil
    /// has no entry, an entry without a foil is the fallback. A value missing at
    /// the selected level stays `None`, so the profile field is left unset
    /// rather than borrowed from another column.
    #[must_use]
    pub fn value(&self, parameter: &str, level: Level, foil_um: u16) -> Option<f64> {
        let row = self.row(parameter)?;
        let mut fallback = None;
        for values in &row.values {
            if values.foil_um == Some(foil_um) {
                return values.levels[level.index()];
            }
            if values.foil_um.is_none() {
                fallback = values.levels[level.index()];
            }
        }
        fallback
    }
}

/// A template field that cannot be used, named as the document spells it.
fn field_error(field: &str, reason: &str) -> DfmError {
    DfmError::Template(format!("{field}: {reason}"))
}

/// Writes one flat field by name.
///
/// The creation table names fields as strings so the mapping stays a table;
/// this is the only place that turns a name into a field.
fn set_field(profile: &mut Profile, field: &str, value: i64) {
    match field {
        "trace_width_nm" => profile.trace_width_nm = value,
        "trace_width_multilayer_nm" => profile.trace_width_multilayer_nm = Some(value),
        "spacing_nm" => profile.spacing_nm = value,
        "spacing_multilayer_nm" => profile.spacing_multilayer_nm = Some(value),
        "drill_min_nm" => profile.drill_min_nm = value,
        "drill_max_nm" => profile.drill_max_nm = value,
        "annular_nm" => profile.annular_nm = value,
        "annular_multilayer_nm" => profile.annular_multilayer_nm = Some(value),
        "copper_to_edge_nm" => profile.copper_to_edge_nm = value,
        "hole_spacing_nm" => profile.hole_spacing_nm = value,
        "mask_expansion_min_nm" => profile.mask_expansion_min_nm = value,
        "mask_expansion_max_nm" => profile.mask_expansion_max_nm = value,
        "mask_web_nm" => profile.mask_web_nm = value,
        "mask_trace_clearance_nm" => profile.mask_trace_clearance_nm = value,
        "silkscreen_width_nm" => profile.silkscreen_width_nm = value,
        "silkscreen_clearance_nm" => profile.silkscreen_clearance_nm = value,
        "via_min_nm" => profile.via_min_nm = value,
        "via_max_nm" => profile.via_max_nm = value,
        "pth_clearance_inner_nm" => profile.pth_clearance_inner_nm = value,
        "npth_clearance_nm" => profile.npth_clearance_nm = value,
        "scored_edge_clearance_nm" => profile.scored_edge_clearance_nm = value,
        "dielectric_min_nm" => profile.dielectric_min_nm = value,
        "microvia_capture_min_nm" => profile.microvia_capture_min_nm = value,
        "microvia_target_min_nm" => profile.microvia_target_min_nm = value,
        "microvia_diameter_min_nm" => profile.microvia_diameter_min_nm = value,
        "microvia_diameter_max_nm" => profile.microvia_diameter_max_nm = value,
        _ => {}
    }
}
