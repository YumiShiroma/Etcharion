//! The board's own vocabulary for a layer.
//!
//! [`LayerKind`] is a coarse bucket the renderer, the DFM rules and the pour
//! kernel reason with: copper, mask, silk, paste, drill, outline, mechanical,
//! other. It is lossy. A board distinguishes `Top` from `Internal` from
//! `Negative Plane`, and the reference program's layer column lists 44 of those
//! words.
//!
//! [`LayerType`] is that vocabulary. It is the stored truth; the bucket is
//! derived from it. The names are the ones the reference dialog shows, and they
//! round-trip through [`Display`] and [`FromStr`], so a project file and a log
//! line use the same words the user sees.

use std::fmt;
use std::str::FromStr;

use crate::board::{LayerKind, LayerSide};

/// The board's own word for a layer.
///
/// Every variant maps to a coarse [`LayerKind`] through
/// [`LayerType::kind`], so code that only cares whether a layer is copper keeps
/// working while the interface shows the real type.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LayerType {
    /// A layer the importer could not classify.
    #[default]
    Graphic,
    /// Top copper.
    Top,
    /// An inner copper layer.
    Internal,
    /// A copper layer drawn as a negative plane.
    NegativePlane,
    /// A copper layer drawn as a positive plane.
    PositivePlane,
    /// Bottom copper.
    Bottom,
    /// The board outline, used for routing and V-score.
    Border,
    /// Top silkscreen.
    SilkscreenTop,
    /// Bottom silkscreen.
    SilkscreenBottom,
    /// Top solder mask.
    SoldermaskTop,
    /// Bottom solder mask.
    SoldermaskBottom,
    /// Top reference designators.
    RefDesTop,
    /// Bottom reference designators.
    RefDesBottom,
    /// A temporary working layer.
    Temporary,
    /// An insulating layer.
    Insulator,
    /// Top paste mask.
    PasteMaskTop,
    /// Bottom paste mask.
    PasteMaskBottom,
    /// Top assembly drawing.
    AssemblyTop,
    /// Bottom assembly drawing.
    AssemblyBottom,
    /// Top outline drawing.
    OutlineTop,
    /// Bottom outline drawing.
    OutlineBottom,
    /// Primary drill data.
    NcPrimary,
    /// Secondary drill data.
    NcSecondary,
    /// A dielectric layer.
    Dielectric,
    /// Dielectric prepreg.
    DielectricPrePreg,
    /// Dielectric core.
    DielectricCore,
    /// A coverlay.
    Coverlay,
    /// Cover coating.
    CoverCoating,
    /// A stiffener.
    Stiffener,
    /// Adhesive.
    Adhesive,
    /// Conductive paste.
    ConductivePaste,
    /// Conductive coating.
    ConductiveCoating,
    /// Non-conductive coating.
    NonConductiveCoat,
    /// A bend area of a rigid-flex board.
    BendArea,
    /// A flex area of a rigid-flex board.
    FlexArea,
    /// A rigid area of a rigid-flex board.
    RigidArea,
    /// Embedded resistors.
    EmbeddedResistors,
    /// Embedded capacitors.
    EmbeddedCapacitors,
    /// Punch or rout data.
    NcPunchRout,
    /// Conductive film.
    ConductiveFilm,
    /// Conductive foil.
    ConductiveFoil,
    /// Bond ply.
    BondPly,
    /// Top placement boundary.
    PlaceBoundTop,
    /// Bottom placement boundary.
    PlaceBoundBottom,
}

impl LayerType {
    /// Every type, in the order the reference dialog lists them.
    pub const ALL: [Self; 44] = [
        Self::Graphic,
        Self::Top,
        Self::Internal,
        Self::NegativePlane,
        Self::PositivePlane,
        Self::Bottom,
        Self::Border,
        Self::SilkscreenTop,
        Self::SilkscreenBottom,
        Self::SoldermaskTop,
        Self::SoldermaskBottom,
        Self::RefDesTop,
        Self::RefDesBottom,
        Self::Temporary,
        Self::Insulator,
        Self::PasteMaskTop,
        Self::PasteMaskBottom,
        Self::AssemblyTop,
        Self::AssemblyBottom,
        Self::OutlineTop,
        Self::OutlineBottom,
        Self::NcPrimary,
        Self::NcSecondary,
        Self::Dielectric,
        Self::DielectricPrePreg,
        Self::DielectricCore,
        Self::Coverlay,
        Self::CoverCoating,
        Self::Stiffener,
        Self::Adhesive,
        Self::ConductivePaste,
        Self::ConductiveCoating,
        Self::NonConductiveCoat,
        Self::BendArea,
        Self::FlexArea,
        Self::RigidArea,
        Self::EmbeddedResistors,
        Self::EmbeddedCapacitors,
        Self::NcPunchRout,
        Self::ConductiveFilm,
        Self::ConductiveFoil,
        Self::BondPly,
        Self::PlaceBoundTop,
        Self::PlaceBoundBottom,
    ];

    /// The coarse bucket the renderer, DFM and the pour kernel reason with.
    #[must_use]
    pub const fn kind(self) -> LayerKind {
        match self {
            Self::Top
            | Self::Internal
            | Self::NegativePlane
            | Self::PositivePlane
            | Self::Bottom => LayerKind::Copper,
            Self::Border => LayerKind::Outline,
            Self::SilkscreenTop | Self::SilkscreenBottom | Self::RefDesTop | Self::RefDesBottom => {
                LayerKind::Silkscreen
            }
            Self::SoldermaskTop | Self::SoldermaskBottom => LayerKind::SolderMask,
            Self::PasteMaskTop | Self::PasteMaskBottom => LayerKind::Paste,
            Self::NcPrimary | Self::NcSecondary | Self::NcPunchRout => LayerKind::Drill,
            Self::AssemblyTop
            | Self::AssemblyBottom
            | Self::OutlineTop
            | Self::OutlineBottom
            | Self::BendArea
            | Self::FlexArea
            | Self::RigidArea
            | Self::PlaceBoundTop
            | Self::PlaceBoundBottom => LayerKind::Mechanical,
            Self::Graphic
            | Self::Temporary
            | Self::Insulator
            | Self::Dielectric
            | Self::DielectricPrePreg
            | Self::DielectricCore
            | Self::Coverlay
            | Self::CoverCoating
            | Self::Stiffener
            | Self::Adhesive
            | Self::ConductivePaste
            | Self::ConductiveCoating
            | Self::NonConductiveCoat
            | Self::EmbeddedResistors
            | Self::EmbeddedCapacitors
            | Self::ConductiveFilm
            | Self::ConductiveFoil
            | Self::BondPly => LayerKind::Other,
        }
    }

    /// The board side the type implies, when it implies one.
    #[must_use]
    pub const fn side(self) -> Option<LayerSide> {
        match self {
            Self::Top
            | Self::SilkscreenTop
            | Self::SoldermaskTop
            | Self::RefDesTop
            | Self::PasteMaskTop
            | Self::AssemblyTop
            | Self::OutlineTop
            | Self::PlaceBoundTop => Some(LayerSide::Top),
            Self::Bottom
            | Self::SilkscreenBottom
            | Self::SoldermaskBottom
            | Self::RefDesBottom
            | Self::PasteMaskBottom
            | Self::AssemblyBottom
            | Self::OutlineBottom
            | Self::PlaceBoundBottom => Some(LayerSide::Bottom),
            Self::Internal
            | Self::NegativePlane
            | Self::PositivePlane
            | Self::Dielectric
            | Self::DielectricPrePreg
            | Self::DielectricCore => Some(LayerSide::Inner),
            _ => None,
        }
    }

    /// The type a bucket and a side stand for, when nothing better is known.
    ///
    /// This is what an importer without layer names, a test and a manual
    /// "add layer" start from.
    #[must_use]
    pub const fn default_for(kind: LayerKind, side: LayerSide) -> Self {
        match (kind, side) {
            (LayerKind::Copper, LayerSide::Top) => Self::Top,
            (LayerKind::Copper, LayerSide::Bottom) => Self::Bottom,
            (LayerKind::Copper, LayerSide::Inner) => Self::Internal,
            // Copper with no side on it is ambiguous; the reference vocabulary
            // has no plain "Copper", so the top is the least surprising guess
            // and the user can change it in the layer table.
            (LayerKind::Copper, LayerSide::None) => Self::Top,
            (LayerKind::SolderMask, LayerSide::Bottom) => Self::SoldermaskBottom,
            (LayerKind::SolderMask, _) => Self::SoldermaskTop,
            (LayerKind::Silkscreen, LayerSide::Bottom) => Self::SilkscreenBottom,
            (LayerKind::Silkscreen, _) => Self::SilkscreenTop,
            (LayerKind::Paste, LayerSide::Bottom) => Self::PasteMaskBottom,
            (LayerKind::Paste, _) => Self::PasteMaskTop,
            (LayerKind::Drill, _) => Self::NcPrimary,
            (LayerKind::Outline, _) => Self::Border,
            (LayerKind::Mechanical, LayerSide::Bottom) => Self::AssemblyBottom,
            (LayerKind::Mechanical, _) => Self::AssemblyTop,
            _ => Self::Graphic,
        }
    }

    /// Where the layer sits in the default render stack.
    ///
    /// The numbers follow `default_layer_rendering_order.jpg`: 1 is the top of
    /// the stack, 25 the bottom, and a lower number paints over a higher one.
    /// The template is by type, so two layers of one type keep the order the
    /// importer gave them.
    #[must_use]
    pub const fn render_rank(self) -> u16 {
        match self {
            Self::OutlineTop => 10,
            Self::SilkscreenTop => 20,
            Self::RefDesTop => 25,
            Self::PasteMaskTop => 30,
            Self::SoldermaskTop => 40,
            Self::Top => 50,
            Self::NegativePlane | Self::PositivePlane => 65,
            Self::DielectricCore => 60,
            Self::Internal => 70,
            Self::DielectricPrePreg => 80,
            Self::Dielectric => 85,
            Self::BendArea | Self::FlexArea | Self::RigidArea => 90,
            Self::Bottom => 110,
            Self::SoldermaskBottom => 120,
            Self::PasteMaskBottom => 130,
            Self::RefDesBottom => 135,
            Self::SilkscreenBottom => 140,
            Self::OutlineBottom => 150,
            Self::Border => 160,
            Self::Graphic => 170,
            Self::AssemblyTop => 190,
            Self::AssemblyBottom => 195,
            Self::NcPrimary => 210,
            Self::NcSecondary => 211,
            Self::NcPunchRout => 212,
            Self::PlaceBoundTop => 240,
            Self::PlaceBoundBottom => 250,
            Self::Insulator
            | Self::Coverlay
            | Self::CoverCoating
            | Self::Stiffener
            | Self::Adhesive
            | Self::ConductivePaste
            | Self::ConductiveCoating
            | Self::NonConductiveCoat
            | Self::EmbeddedResistors
            | Self::EmbeddedCapacitors
            | Self::ConductiveFilm
            | Self::ConductiveFoil
            | Self::BondPly
            | Self::Temporary => 180,
        }
    }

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
        if looks_like_border(&lower) {
            return Self::Border;
        }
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
                    Self::Graphic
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
            rest = &tail[1.min(tail.len())..];
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_round_trips() {
        for kind in LayerType::ALL {
            let text = kind.to_string();
            assert_eq!(text.parse::<LayerType>(), Ok(kind), "{text}");
        }
    }

    #[test]
    fn the_names_are_the_reference_names() {
        assert_eq!(LayerType::Top.to_string(), "Top");
        assert_eq!(LayerType::NegativePlane.to_string(), "Negative Plane");
        assert_eq!(
            LayerType::NonConductiveCoat.to_string(),
            "Non-Conductive Coat"
        );
        assert_eq!(LayerType::PlaceBoundBottom.to_string(), "PlaceBoundBottom");
        assert_eq!(LayerType::ALL.len(), 44);
    }

    #[test]
    fn every_type_has_a_bucket_and_the_side_agrees() {
        for kind in LayerType::ALL {
            let bucket = kind.kind();
            if let Some(side) = kind.side() {
                assert_eq!(
                    LayerType::default_for(bucket, side).kind(),
                    bucket,
                    "{kind} maps to {bucket:?} but no default covers it"
                );
            }
        }
    }

    #[test]
    fn gerber_extensions_map_to_the_usual_types() {
        assert_eq!(
            LayerType::from_gerber_extension("gtl"),
            Some(LayerType::Top)
        );
        assert_eq!(
            LayerType::from_gerber_extension(".GBO"),
            Some(LayerType::SilkscreenBottom)
        );
        assert_eq!(
            LayerType::from_gerber_extension("g2"),
            Some(LayerType::Internal)
        );
        assert_eq!(
            LayerType::from_gerber_extension("gko"),
            Some(LayerType::Border)
        );
        assert_eq!(
            LayerType::from_gerber_extension("gm1"),
            Some(LayerType::Border)
        );
        assert_eq!(LayerType::from_gerber_extension("txt"), None);
        assert_eq!(LayerType::from_gerber_extension("g99"), None);
    }

    #[test]
    fn kicad_names_map_to_the_reference_types() {
        let cases = [
            (
                "video-F_Cu.gtl",
                LayerKind::Copper,
                LayerSide::Top,
                LayerType::Top,
            ),
            (
                "video-B_Cu.gbl",
                LayerKind::Copper,
                LayerSide::Bottom,
                LayerType::Bottom,
            ),
            (
                "video-In1_Cu.g1",
                LayerKind::Copper,
                LayerSide::Inner,
                LayerType::Internal,
            ),
            (
                "video-F_Mask.gts",
                LayerKind::SolderMask,
                LayerSide::Top,
                LayerType::SoldermaskTop,
            ),
            (
                "video-B_Mask.gbs",
                LayerKind::SolderMask,
                LayerSide::Bottom,
                LayerType::SoldermaskBottom,
            ),
            (
                "video-F_Paste.gtp",
                LayerKind::Paste,
                LayerSide::Top,
                LayerType::PasteMaskTop,
            ),
            (
                "video-B_Paste.gbp",
                LayerKind::Paste,
                LayerSide::Bottom,
                LayerType::PasteMaskBottom,
            ),
            (
                "video-F_Silkscreen.gto",
                LayerKind::Silkscreen,
                LayerSide::Top,
                LayerType::SilkscreenTop,
            ),
            (
                "video-B_Silkscreen.gbo",
                LayerKind::Silkscreen,
                LayerSide::Bottom,
                LayerType::SilkscreenBottom,
            ),
            (
                "video-Edge_Cuts.gm1",
                LayerKind::Outline,
                LayerSide::None,
                LayerType::Border,
            ),
            (
                "video-F_Courtyard.gbr",
                LayerKind::Mechanical,
                LayerSide::Top,
                LayerType::PlaceBoundTop,
            ),
            (
                "video-F_Fab.gbr",
                LayerKind::Mechanical,
                LayerSide::Top,
                LayerType::AssemblyTop,
            ),
            (
                "video-User_Drawings.gbr",
                LayerKind::Mechanical,
                LayerSide::None,
                LayerType::Graphic,
            ),
            (
                "video.drl",
                LayerKind::Drill,
                LayerSide::None,
                LayerType::NcPrimary,
            ),
            (
                "video-NPTH.drl",
                LayerKind::Drill,
                LayerSide::None,
                LayerType::NcSecondary,
            ),
        ];
        for (name, kind, side, expected) in cases {
            assert_eq!(LayerType::from_name(name, kind, side), expected, "{name}");
        }
    }

    #[test]
    fn a_layer_reads_its_type_from_its_name() {
        use crate::board::Layer;
        let cases = [
            (
                "video-F_Cu.gtl",
                LayerKind::Copper,
                LayerSide::Top,
                LayerType::Top,
            ),
            (
                "video-In1_Cu.g1",
                LayerKind::Copper,
                LayerSide::Inner,
                LayerType::Internal,
            ),
            (
                "video-B_Cu.gbl",
                LayerKind::Copper,
                LayerSide::Bottom,
                LayerType::Bottom,
            ),
            (
                "video-F_Paste.gtp",
                LayerKind::Paste,
                LayerSide::Top,
                LayerType::PasteMaskTop,
            ),
            (
                "video-Edge_Cuts.gm1",
                LayerKind::Outline,
                LayerSide::None,
                LayerType::Border,
            ),
        ];
        for (name, kind, side, expected) in cases {
            let layer = Layer::new(name, kind, side);
            assert_eq!(layer.ty, expected, "{name}");
            assert_eq!(layer.kind(), kind, "{name}");
        }
    }

    #[test]
    fn file_functions_are_authoritative() {
        assert_eq!(
            LayerType::from_file_function("Soldermask,Top"),
            Some((LayerType::SoldermaskTop, LayerSide::Top))
        );
        assert_eq!(
            LayerType::from_file_function("Copper,L2,Inr"),
            Some((LayerType::Internal, LayerSide::Inner))
        );
        assert_eq!(
            LayerType::from_file_function("Legend,Bot"),
            Some((LayerType::SilkscreenBottom, LayerSide::Bottom))
        );
        assert_eq!(
            LayerType::from_file_function("Paste,Top"),
            Some((LayerType::PasteMaskTop, LayerSide::Top))
        );
        assert_eq!(
            LayerType::from_file_function("Profile,NP"),
            Some((LayerType::Border, LayerSide::None))
        );
        assert_eq!(
            LayerType::from_file_function("Assembly,Bot"),
            Some((LayerType::AssemblyBottom, LayerSide::Bottom))
        );
        assert_eq!(LayerType::from_file_function(""), None);
        assert_eq!(LayerType::from_file_function("Other,Comment"), None);
        assert_eq!(LayerType::from_file_function("Mechanical,Top"), None);
        assert_eq!(
            LayerType::from_file_function("Other,RefDes,Top"),
            Some((LayerType::RefDesTop, LayerSide::Top))
        );
    }

    #[test]
    fn a_plane_says_which_polarity_it_uses() {
        let name = "board-In2-Plane.g2";
        assert_eq!(
            LayerType::from_name(name, LayerKind::Copper, LayerSide::Inner),
            LayerType::NegativePlane
        );
        let positive = "board-In2-Positive-Plane.g2";
        assert_eq!(
            LayerType::from_name(positive, LayerKind::Copper, LayerSide::Inner),
            LayerType::PositivePlane
        );
    }

    #[test]
    fn a_name_without_spaces_still_parses() {
        assert_eq!(
            "negativeplane".parse::<LayerType>(),
            Ok(LayerType::NegativePlane)
        );
        assert_eq!(
            "paste_mask_top".parse::<LayerType>(),
            Ok(LayerType::PasteMaskTop)
        );
        assert_eq!("nonsense".parse::<LayerType>(), Err(()));
    }
}

/// The two colours a layer draws with.
///
/// A board tells a flash from a trace on the same layer by colour: a pad and the
/// track that reaches it are both copper, and a single colour per layer makes
/// them indistinguishable. The defaults come from the layer type; the user
/// changes them per layer.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LayerColors {
    /// Flashes and pads.
    pub flash: [u8; 4],
    /// Traces, arcs and regions.
    pub draw: [u8; 4],
}

impl LayerColors {
    /// The defaults for a type.
    #[must_use]
    pub const fn default_for(ty: LayerType) -> Self {
        let colour = match ty.kind() {
            LayerKind::Copper => match ty.side() {
                Some(LayerSide::Top) => [217, 46, 36, 255],
                Some(LayerSide::Bottom) => [41, 97, 224, 255],
                Some(LayerSide::Inner) => [140, 128, 41, 255],
                _ => [102, 179, 77, 255],
            },
            LayerKind::SolderMask => [89, 140, 77, 77],
            LayerKind::Silkscreen => [242, 242, 235, 255],
            LayerKind::Paste => [191, 191, 191, 140],
            LayerKind::Drill => [38, 38, 38, 255],
            LayerKind::Outline => [255, 217, 51, 255],
            LayerKind::Mechanical => [140, 140, 153, 255],
            LayerKind::Other => [153, 153, 166, 255],
        };
        Self {
            flash: colour,
            draw: colour,
        }
    }
}

impl Default for LayerColors {
    fn default() -> Self {
        Self::default_for(LayerType::Graphic)
    }
}

#[cfg(test)]
mod colour_tests {
    use super::*;

    #[test]
    fn copper_takes_its_colour_from_the_side() {
        let top = LayerColors::default_for(LayerType::Top);
        let bottom = LayerColors::default_for(LayerType::Bottom);
        let inner = LayerColors::default_for(LayerType::Internal);
        assert_ne!(top.flash, bottom.flash);
        assert_ne!(top.flash, inner.flash);
        assert_eq!(top.flash, top.draw, "a fresh layer draws both alike");
    }

    #[test]
    fn every_type_gets_an_opaque_or_intentional_alpha() {
        for ty in LayerType::ALL {
            let colours = LayerColors::default_for(ty);
            assert!(colours.flash[3] > 0, "{ty} is invisible");
            assert!(colours.draw[3] > 0, "{ty} draws nothing");
        }
    }
}
