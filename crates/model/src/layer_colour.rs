//! The two colours a layer draws with, and the sets their defaults come from.
//!
//! The rules are the reference program's: copper splits by side, everything
//! else by kind, and a layer starts on both its flash and draw colours so an
//! untouched board looks the way the importer found it.

use serde::{Deserialize, Serialize};

use crate::board::{LayerKind, LayerSide};
use crate::layer_type::LayerType;

/// The two colours a layer draws with.
///
/// A board tells a flash from a trace on the same layer by colour: a pad and the
/// track that reaches it are both copper, and a single colour per layer makes
/// them indistinguishable. The defaults come from the layer type; the user
/// changes them per layer.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerColors {
    /// Flashes and pads.
    pub flash: [u8; 4],
    /// Traces, arcs and regions.
    pub draw: [u8; 4],
}

/// The bucket a layer's default colours come from.
///
/// [`LayerColors::default_for`] branches on the kind and, for copper, on the
/// side, so the forty-four types share eleven colour sets. An editor lists the
/// sets, not the types: "Top copper" is one colour whether it is a pad, a plane
/// or a trace.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColourSlot {
    /// Top copper.
    TopCopper,
    /// Bottom copper.
    BottomCopper,
    /// An inner copper layer.
    InnerCopper,
    /// Solder mask, top or bottom.
    SolderMask,
    /// Silkscreen and the reference designators.
    Silkscreen,
    /// Paste mask, top or bottom.
    Paste,
    /// Drill data.
    Drill,
    /// The board outline.
    Outline,
    /// Mechanical drawings.
    Mechanical,
    /// Anything left over.
    Other,
}

impl ColourSlot {
    /// Every set, in the order the editor lists them.
    pub const ALL: [Self; 10] = [
        Self::TopCopper,
        Self::BottomCopper,
        Self::InnerCopper,
        Self::SolderMask,
        Self::Silkscreen,
        Self::Paste,
        Self::Drill,
        Self::Outline,
        Self::Mechanical,
        Self::Other,
    ];

    /// The set a layer type draws its default from.
    #[must_use]
    pub const fn of(ty: LayerType) -> Self {
        match ty.kind() {
            LayerKind::Copper => match ty.side() {
                Some(LayerSide::Top) => Self::TopCopper,
                Some(LayerSide::Bottom) => Self::BottomCopper,
                Some(LayerSide::Inner) => Self::InnerCopper,
                // A copper type always names its side; the fallback keeps the
                // match total without inventing a set nothing can reach.
                _ => Self::TopCopper,
            },
            LayerKind::SolderMask => Self::SolderMask,
            LayerKind::Silkscreen => Self::Silkscreen,
            LayerKind::Paste => Self::Paste,
            LayerKind::Drill => Self::Drill,
            LayerKind::Outline => Self::Outline,
            LayerKind::Mechanical => Self::Mechanical,
            LayerKind::Other => Self::Other,
        }
    }

    /// The slot's position in [`Self::ALL`], used by the theme tables.
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::TopCopper => 0,
            Self::BottomCopper => 1,
            Self::InnerCopper => 2,
            Self::SolderMask => 3,
            Self::Silkscreen => 4,
            Self::Paste => 5,
            Self::Drill => 6,
            Self::Outline => 7,
            Self::Mechanical => 8,
            Self::Other => 9,
        }
    }

    /// The stable name used as a key in a stored preference.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TopCopper => "top_copper",
            Self::BottomCopper => "bottom_copper",
            Self::InnerCopper => "inner_copper",
            Self::SolderMask => "solder_mask",
            Self::Silkscreen => "silkscreen",
            Self::Paste => "paste",
            Self::Drill => "drill",
            Self::Outline => "outline",
            Self::Mechanical => "mechanical",
            Self::Other => "other",
        }
    }

    /// The colours a layer of this set starts with.
    ///
    /// The two are different hues, not shades: a pad and the track that reaches
    /// it are both copper, and a picture where they share one colour cannot say
    /// which is which. Pads take the strong colour, traces and planes the muted
    /// one that suits a background.
    #[must_use]
    pub const fn colours(self) -> LayerColors {
        let (flash, draw) = match self {
            Self::TopCopper => ([217, 46, 36, 255], [230, 150, 60, 255]),
            Self::BottomCopper => ([41, 97, 224, 255], [70, 200, 220, 255]),
            Self::InnerCopper => ([140, 128, 41, 255], [214, 198, 90, 255]),
            Self::SolderMask => ([89, 140, 77, 77], [150, 200, 130, 60]),
            Self::Silkscreen => ([242, 242, 235, 255], [200, 200, 190, 255]),
            Self::Paste => ([191, 191, 191, 140], [150, 150, 150, 110]),
            Self::Drill => ([38, 38, 38, 255], [90, 90, 90, 255]),
            Self::Outline => ([255, 217, 51, 255], [200, 170, 40, 255]),
            Self::Mechanical => ([140, 140, 153, 255], [170, 170, 180, 255]),
            Self::Other => ([153, 153, 166, 255], [185, 185, 195, 255]),
        };
        LayerColors { flash, draw }
    }
}

impl LayerColors {
    /// The defaults for a type.
    #[must_use]
    pub const fn default_for(ty: LayerType) -> Self {
        ColourSlot::of(ty).colours()
    }

    /// The colours a panel's construction drawings use.
    ///
    /// A V-cut scribe and a mouse-bite bridge are marks laid over the artwork,
    /// not copper, so they take the outline set and read in the same yellow the
    /// panel map paints them in. An `Other` layer that is not one of these keeps
    /// the grey [`ColourSlot::Other`] set an imported document uses.
    pub const PANEL: Self = ColourSlot::Outline.colours();

    /// The colours a part overlay starts with.
    ///
    /// A part frame is an assembly drawing laid over the artwork, not copper,
    /// mask or silk it would be mistaken for, so it takes the neutral
    /// mechanical set. The two sides keep their own copy, which lets a board
    /// tell its top and bottom overlays apart.
    pub const PARTS: Self = ColourSlot::Mechanical.colours();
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
        assert_ne!(top.flash, top.draw, "a pad and a trace share a hue");
        assert_ne!(bottom.flash, bottom.draw, "a pad and a trace share a hue");
    }

    #[test]
    fn a_part_overlay_takes_the_mechanical_drawing_set() {
        assert_eq!(LayerColors::PARTS, ColourSlot::Mechanical.colours());
        assert_ne!(
            LayerColors::PARTS.flash,
            LayerColors::PARTS.draw,
            "the frame and its crosshair share a hue"
        );
    }

    #[test]
    fn a_type_draws_with_the_colours_of_its_slot() {
        for ty in LayerType::ALL {
            assert_eq!(
                LayerColors::default_for(ty),
                ColourSlot::of(ty).colours(),
                "{ty} left its slot"
            );
        }
    }

    #[test]
    fn every_slot_is_named_once_and_reachable() {
        let mut names = std::collections::BTreeSet::new();
        for slot in ColourSlot::ALL {
            assert!(names.insert(slot.name()), "{} is listed twice", slot.name());
        }
        let mut used = std::collections::BTreeSet::new();
        for ty in LayerType::ALL {
            used.insert(ColourSlot::of(ty));
        }
        assert_eq!(used.len(), ColourSlot::ALL.len(), "a slot matches no type");
    }

    #[test]
    fn copper_splits_by_side_and_the_rest_by_kind() {
        assert_eq!(ColourSlot::of(LayerType::Top), ColourSlot::TopCopper);
        assert_eq!(ColourSlot::of(LayerType::Bottom), ColourSlot::BottomCopper);
        assert_eq!(ColourSlot::of(LayerType::Internal), ColourSlot::InnerCopper);
        assert_eq!(
            ColourSlot::of(LayerType::PositivePlane),
            ColourSlot::InnerCopper
        );
        assert_eq!(
            ColourSlot::of(LayerType::SoldermaskTop),
            ColourSlot::SolderMask
        );
        assert_eq!(
            ColourSlot::of(LayerType::SilkscreenBottom),
            ColourSlot::Silkscreen
        );
        assert_eq!(ColourSlot::of(LayerType::NcPrimary), ColourSlot::Drill);
        assert_eq!(ColourSlot::of(LayerType::Border), ColourSlot::Outline);
        assert_eq!(ColourSlot::of(LayerType::Graphic), ColourSlot::Other);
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
