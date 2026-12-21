//! Turning a file name, an X2 function or an extension into a [`LayerType`].
//!
//! These are the string tables and the guesses over them: the coarse bucket and
//! side the importer already knows pick the family, and the words in the name
//! pick the variant. The display names and their parser live here too, so a
//! name that is written and a name that is read come from one table.

use std::fmt;
use std::str::FromStr;

use super::LayerType;
use crate::board::{LayerKind, LayerSide};

impl LayerType {
    /// The type a Gerber X2 `%TF.FileFunction%` attribute stands for.
    ///
    /// The attribute is authoritative when it is present: a file named
    /// `board.gbr` with `Soldermask,Top` is a mask layer whatever its name says.
    #[must_use]
    pub fn from_file_function(value: &str) -> Option<(Self, LayerSide)> {
        let tokens: Vec<String> = value
            .split(',')
            .map(|token| token.trim().to_ascii_lowercase())
            .filter(|token| !token.is_empty())
            .collect();
        let head = tokens.first()?.as_str();
        let mut side = LayerSide::None;
        for token in &tokens[1..] {
            if token.contains("top") || token.contains("front") {
                side = LayerSide::Top;
            } else if token.contains("bot") || token.contains("back") {
                side = LayerSide::Bottom;
            } else if token.contains("inn") || token.contains("inr") {
                side = LayerSide::Inner;
            }
        }
        let bottom = side == LayerSide::Bottom;
        let found = match head {
            "copper" => match side {
                LayerSide::Bottom => Self::Bottom,
                LayerSide::Inner => Self::Internal,
                _ => Self::Top,
            },
            "soldermask" | "carbonmask" | "goldmask" | "heatsinkmask" | "peelablemask"
            | "silvermask" | "tinmask" => {
                if bottom {
                    Self::SoldermaskBottom
                } else {
                    Self::SoldermaskTop
                }
            }
            "legend" | "silkscreen" => {
                if bottom {
                    Self::SilkscreenBottom
                } else {
                    Self::SilkscreenTop
                }
            }
            "paste" => {
                if bottom {
                    Self::PasteMaskBottom
                } else {
                    Self::PasteMaskTop
                }
            }
            "profile" | "vcut" => {
                side = LayerSide::None;
                Self::Border
            }
            "assembly" => {
                if bottom {
                    Self::AssemblyBottom
                } else {
                    Self::AssemblyTop
                }
            }
            "glue" => Self::Adhesive,
            "drill" => Self::NcPrimary,
            "plated" if tokens.iter().any(|token| token == "drill") => Self::NcPrimary,
            "nonplated" | "non-plated" if tokens.iter().any(|token| token == "drill") => {
                Self::NcSecondary
            }
            "rout" | "depthrout" => Self::NcPunchRout,
            "other" if tokens.iter().any(|token| token.contains("refdes")) => {
                if bottom {
                    Self::RefDesBottom
                } else {
                    Self::RefDesTop
                }
            }
            // `Other` is the attribute's way of saying "not fabrication data",
            // and `Mechanical` says even less: overriding a `F_Courtyard` or
            // `B_Fab` file with either would lose the type its name carries.
            "other" | "mechanical" => return None,
            _ => return None,
        };
        Some((found, side))
    }

    /// Whether a name or extension stands for the board outline.
    ///
    /// A name that says Border, Edge_Cuts, Outline or Profile, or a `.gko`
    /// keep-out extension, is unambiguous: several separate contours on such a
    /// layer are a panel of boards, not a milling route.
    #[must_use]
    pub fn looks_like_border(name: &str) -> bool {
        looks_like_border(&name.to_ascii_lowercase())
    }

    /// The type a fabricator's file name stands for.
    ///
    /// Names are the weakest signal after the extension, but they are the only
    /// one most files carry: `F_Cu`, `B.Mask`, `Edge_Cuts`, `In1_Cu`,
    /// `F.Courtyard` and their friends. The coarse bucket and side from
    /// `classify` decide the family; the words in the name pick the variant.
    #[must_use]
    pub fn from_name(name: &str, kind: LayerKind, side: LayerSide) -> Self {
        let lower = name.to_ascii_lowercase();
        if looks_like_border(&lower) {
            return Self::Border;
        }
        // A Gerber extension says bottom only when it is one of the bottom
        // ones: `.gbr` starts with `.gb` and is not a bottom layer.
        let bottom = side == LayerSide::Bottom
            || lower.contains("_b_")
            || lower.contains("-b_")
            || lower.contains("bottom")
            || lower.contains("_bot")
            || [".gbl", ".gbs", ".gbo", ".gbp", ".gba"]
                .iter()
                .any(|extension| lower.ends_with(extension));
        match kind {
            LayerKind::Copper => {
                if inner_index(&lower).is_some() || side == LayerSide::Inner {
                    if lower.contains("plane") {
                        if lower.contains("pos") {
                            Self::PositivePlane
                        } else {
                            Self::NegativePlane
                        }
                    } else {
                        Self::Internal
                    }
                } else if lower.contains("plane") && lower.contains("pos") {
                    Self::PositivePlane
                } else if lower.contains("plane") {
                    Self::NegativePlane
                } else if bottom {
                    Self::Bottom
                } else {
                    Self::Top
                }
            }
            LayerKind::SolderMask => {
                if bottom {
                    Self::SoldermaskBottom
                } else {
                    Self::SoldermaskTop
                }
            }
            LayerKind::Silkscreen => {
                if lower.contains("refdes") || lower.contains("ref des") {
                    if bottom {
                        Self::RefDesBottom
                    } else {
                        Self::RefDesTop
                    }
                } else if bottom {
                    Self::SilkscreenBottom
                } else {
                    Self::SilkscreenTop
                }
            }
            LayerKind::Paste => {
                if bottom {
                    Self::PasteMaskBottom
                } else {
                    Self::PasteMaskTop
                }
            }
            LayerKind::Drill => {
                if lower.contains("rout") || lower.contains("mill") {
                    Self::NcPunchRout
                } else if lower.contains("npth")
                    || lower.contains("secondary")
                    || lower.contains("_2.")
                {
                    Self::NcSecondary
                } else {
                    Self::NcPrimary
                }
            }
            LayerKind::Outline => Self::Border,
            LayerKind::Mechanical => {
                if lower.contains("courtyard") {
                    if bottom {
                        Self::PlaceBoundBottom
                    } else {
                        Self::PlaceBoundTop
                    }
                } else if lower.contains("fab") || lower.contains("assembly") {
                    if bottom {
                        Self::AssemblyBottom
                    } else {
                        Self::AssemblyTop
                    }
                } else {
                    // A mechanical layer without a more specific word keeps the
                    // mechanical bucket. `Graphic` is `Other`, so returning it
                    // here made a `.gm1` file a Mechanical layer in the Gerber
                    // classifier and an Other layer in the model.
                    Self::default_for(LayerKind::Mechanical, side)
                }
            }
            LayerKind::Other => Self::Graphic,
        }
    }

    /// The type a Gerber file extension stands for, when it stands for one.
    ///
    /// The extension is the weakest signal there is: X2 file functions win over
    /// it, and a manufacturer's own extension is not in this table at all.
    #[must_use]
    pub fn from_gerber_extension(extension: &str) -> Option<Self> {
        let extension = extension.trim_start_matches('.').to_lowercase();
        let found = match extension.as_str() {
            "gtl" => Self::Top,
            "gbl" => Self::Bottom,
            "gts" => Self::SoldermaskTop,
            "gbs" => Self::SoldermaskBottom,
            "gto" => Self::SilkscreenTop,
            "gbo" => Self::SilkscreenBottom,
            "gtp" => Self::PasteMaskTop,
            "gbp" => Self::PasteMaskBottom,
            "gko" | "gm1" | "gm2" => Self::Border,
            "gta" => Self::AssemblyTop,
            "gba" => Self::AssemblyBottom,
            "gbr" | "art" | "pho" => Self::Graphic,
            other => {
                let inner = other.strip_prefix('g')?;
                let number = inner.parse::<u32>().ok()?;
                if (1..=30).contains(&number) {
                    Self::Internal
                } else {
                    return None;
                }
            }
        };
        Some(found)
    }
}

impl fmt::Display for LayerType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Graphic => "Graphic",
            Self::Top => "Top",
            Self::Internal => "Internal",
            Self::NegativePlane => "Negative Plane",
            Self::PositivePlane => "Positive Plane",
            Self::Bottom => "Bottom",
            Self::Border => "Border",
            Self::SilkscreenTop => "Silkscreen Top",
            Self::SilkscreenBottom => "Silkscreen Bottom",
            Self::SoldermaskTop => "Soldermask Top",
            Self::SoldermaskBottom => "Soldermask Bottom",
            Self::RefDesTop => "Ref Des Top",
            Self::RefDesBottom => "Ref Des Bottom",
            Self::Temporary => "Temporary",
            Self::Fiducial => "Fiducial",
            Self::Insulator => "Insulator",
            Self::PasteMaskTop => "Paste Mask Top",
            Self::PasteMaskBottom => "Paste Mask Bottom",
            Self::AssemblyTop => "Assembly Top",
            Self::AssemblyBottom => "Assembly Bottom",
            Self::OutlineTop => "Outline Top",
            Self::OutlineBottom => "Outline Bottom",
            Self::NcPrimary => "NC Primary",
            Self::NcSecondary => "NC Secondary",
            Self::Dielectric => "Dielectric",
            Self::DielectricPrePreg => "Dielectric PrePreg",
            Self::DielectricCore => "Dielectric Core",
            Self::Coverlay => "Coverlay",
            Self::CoverCoating => "Cover Coating",
            Self::Stiffener => "Stiffener",
            Self::Adhesive => "Adhesive",
            Self::ConductivePaste => "Conductive Paste",
            Self::ConductiveCoating => "Conductive Coating",
            Self::NonConductiveCoat => "Non-Conductive Coat",
            Self::BendArea => "Bend Area",
            Self::FlexArea => "Flex Area",
            Self::RigidArea => "Rigid Area",
            Self::EmbeddedResistors => "Embedded Resistors",
            Self::EmbeddedCapacitors => "Embedded Capacitors",
            Self::NcPunchRout => "NC PunchRout",
            Self::ConductiveFilm => "Conductive Film",
            Self::ConductiveFoil => "Conductive Foil",
            Self::BondPly => "BondPly",
            Self::PlaceBoundTop => "PlaceBoundTop",
            Self::PlaceBoundBottom => "PlaceBoundBottom",
        };
        formatter.write_str(name)
    }
}

impl FromStr for LayerType {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        // The reference dialog writes the names in prose; a project file may
        // also carry them without the spaces or with underscores.
        let folded = text.to_lowercase().replace([' ', '_', '-'], "");
        let found = Self::ALL.into_iter().find(|candidate| {
            candidate
                .to_string()
                .to_lowercase()
                .replace([' ', '_', '-'], "")
                == folded
        });
        found.ok_or(())
    }
}

/// Whether a name stands for the board outline.
///
/// A board outline is a border whatever bucket the importer guessed: a
/// `DOCUMENT` layer named `EDGE.CUTS` is still the outline.
fn looks_like_border(lower: &str) -> bool {
    [
        "edge_cuts",
        "edge.cuts",
        "edge cuts",
        "border",
        "profile",
        "outline",
        ".gko",
        "-gko",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

/// The inner copper number a name carries, if it carries one.
fn inner_index(lower: &str) -> Option<u32> {
    for marker in ["in", ".g"] {
        let mut rest = lower;
        while let Some(at) = rest.find(marker) {
            let tail = &rest[at + marker.len()..];
            let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
            if !digits.is_empty()
                && let Ok(number) = digits.parse::<u32>()
                && (1..=30).contains(&number)
            {
                return Some(number);
            }
            let Some(first) = tail.chars().next() else {
                break;
            };
            rest = &tail[first.len_utf8()..];
        }
    }
    None
}
