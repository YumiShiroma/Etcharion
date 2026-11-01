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
