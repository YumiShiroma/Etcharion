//! The board's own vocabulary for a layer.
//!
//! [`LayerKind`] is a coarse bucket the renderer, the DFM rules and the pour
//! kernel reason with: copper, mask, silk, paste, drill, outline, mechanical,
//! other. It is lossy. A board distinguishes `Top` from `Internal` from
//! `Negative Plane`, and the reference program's layer column lists 44 of those
//! words; the fiducial layer is this project's own addition on top.
//!
//! [`LayerType`] is that vocabulary. It is the stored truth; the bucket is
//! derived from it. The names are the ones the reference dialog shows, and they
//! round-trip through [`std::fmt::Display`] and [`std::str::FromStr`], so a project file and a log
//! line use the same words the user sees.

use crate::board::{LayerKind, LayerSide};

mod classify;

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
    /// The board outline, used for routing and V-cut.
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
    /// Flash marks collected for the paste stencil: one per picked pad, on the
    /// stencil's own registration layer.
    Fiducial,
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
    pub const ALL: [Self; 45] = [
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
        Self::Fiducial,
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
            | Self::Fiducial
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
            | Self::Temporary
            | Self::Fiducial => 180,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::LayerColors;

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
        assert_eq!(LayerType::ALL.len(), 45);
    }

    #[test]
    fn the_fiducial_type_is_neutral_and_sideless() {
        let fiducial = LayerType::Fiducial;
        assert_eq!(fiducial.kind(), LayerKind::Other);
        assert_eq!(fiducial.side(), None);
        assert_eq!(fiducial.to_string(), "Fiducial");
        assert_eq!("fiducial".parse::<LayerType>(), Ok(fiducial));
        assert_eq!(LayerColors::default_for(fiducial), LayerColors::default());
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
                LayerType::AssemblyTop,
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
    fn an_unqualified_mechanical_name_keeps_its_kind() {
        // The Gerber classifier calls `.gm1` Mechanical; the constructor must
        // not turn that into Graphic, whose bucket is Other.
        let layer = crate::board::Layer::new(
            "board.gm1",
            crate::board::LayerKind::Mechanical,
            crate::board::LayerSide::None,
        );
        assert_eq!(layer.kind(), crate::board::LayerKind::Mechanical);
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
        assert_eq!(
            LayerType::from_file_function("Plated,1,10,PTH,Drill"),
            Some((LayerType::NcPrimary, LayerSide::None))
        );
        assert_eq!(
            LayerType::from_file_function("NonPlated,1,10,NPTH,Drill"),
            Some((LayerType::NcSecondary, LayerSide::None))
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
    fn non_ascii_names_do_not_split_inside_a_character() {
        let name = "плата_in🦀_bot";
        assert_eq!(
            LayerType::from_name(name, LayerKind::Copper, LayerSide::None),
            LayerType::Bottom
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
