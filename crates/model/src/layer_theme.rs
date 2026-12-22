//! Named preset palettes for the ten [`ColourSlot`] colour sets.
//!
//! Every preset except [`LayerTheme::Default`] is the approved opaque palette
//! from the private design review; `Default` is the program's original set
//! (including its translucent mask and paste). The drill colours are identical
//! in every preset and match the original build.

use crate::layer_colour::{ColourSlot, LayerColors};
use crate::layer_type::LayerType;

/// A selectable default palette for all layer colour sets.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LayerTheme {
    /// The original built-in colours of the program.
    #[default]
    Default,
    /// The Nord preset.
    Nord,
    /// The Solarized preset.
    Solarized,
    /// The Gruvbox preset.
    Gruvbox,
    /// The Catppuccin Mocha preset.
    Catppuccin,
    /// The One Dark preset.
    OneDark,
    /// The Dracula preset.
    Dracula,
    /// The Classic EDA preset.
    Classic,
    /// The Терракота preset.
    Terracotta,
    /// The Лес preset.
    Forest,
    /// The Неон preset.
    Neon,
    /// The Kanagawa Wave preset.
    KanagawaWave,
    /// The Kanagawa Dragon preset.
    KanagawaDragon,
    /// The Kanagawa Lotus preset.
    KanagawaLotus,
}

impl LayerTheme {
    /// Every preset, in the order the Preferences selector lists them.
    pub const ALL: [Self; 14] = [
        Self::Default,
        Self::Nord,
        Self::Solarized,
        Self::Gruvbox,
        Self::Catppuccin,
        Self::OneDark,
        Self::Dracula,
        Self::Classic,
        Self::Terracotta,
        Self::Forest,
        Self::Neon,
        Self::KanagawaWave,
        Self::KanagawaDragon,
        Self::KanagawaLotus,
    ];

    /// Stable identifier stored in the layout file and the design notes.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Nord => "nord",
            Self::Solarized => "solarized",
            Self::Gruvbox => "gruvbox",
            Self::Catppuccin => "catppuccin",
            Self::OneDark => "onedark",
            Self::Dracula => "dracula",
            Self::Classic => "classic",
            Self::Terracotta => "terracotta",
            Self::Forest => "forest",
            Self::Neon => "neon",
            Self::KanagawaWave => "kanagawa_wave",
            Self::KanagawaDragon => "kanagawa_dragon",
            Self::KanagawaLotus => "kanagawa_lotus",
        }
    }

    /// Looks up a stored identifier; unknown values return `None`.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.id() == id)
    }

    /// Colours this preset gives `slot`.
    #[must_use]
    pub const fn colours(self, slot: ColourSlot) -> LayerColors {
        if matches!(self, Self::Default) {
            return slot.colours();
        }
        let table: &[LayerColors; 10] = match self {
            Self::Default => return slot.colours(),
            Self::Nord => &NORD,
            Self::Solarized => &SOLARIZED,
            Self::Gruvbox => &GRUVBOX,
            Self::Catppuccin => &CATPPUCCIN,
            Self::OneDark => &ONEDARK,
            Self::Dracula => &DRACULA,
            Self::Classic => &CLASSIC,
            Self::Terracotta => &TERRACOTTA,
            Self::Forest => &FOREST,
            Self::Neon => &NEON,
            Self::KanagawaWave => &KANAGAWAWAVE,
            Self::KanagawaDragon => &KANAGAWADRAGON,
            Self::KanagawaLotus => &KANAGAWALOTUS,
        };
        table[slot.index()]
    }

    /// Default colours for a layer type in this preset.
    #[must_use]
    pub const fn default_for(self, ty: LayerType) -> LayerColors {
        self.colours(ColourSlot::of(ty))
    }
}

const fn rgb(hex: u32) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

const fn pair(flash: u32, draw: u32) -> LayerColors {
    LayerColors {
        flash: rgb(flash),
        draw: rgb(draw),
    }
}

const NORD: [LayerColors; 10] = [
    pair(0xBF616A, 0xD08770),
    pair(0x5E81AC, 0x88C0D0),
    pair(0xB48EAD, 0x7F6A9E),
    pair(0xA3BE8C, 0x6F8F63),
    pair(0xECEFF4, 0xD8DEE9),
    pair(0xC7CEDB, 0x8A94A8),
    pair(0x262626, 0x5A5A5A),
    pair(0xEBCB8B, 0xC2A15E),
    pair(0x7E8CA3, 0xB4C0D2),
    pair(0x9B928C, 0xCCC4BC),
];

const SOLARIZED: [LayerColors; 10] = [
    pair(0xDC322F, 0xCB4B16),
    pair(0x268BD2, 0x2AA198),
    pair(0x6C71C4, 0x4C5099),
    pair(0x859900, 0x5F7200),
    pair(0xEEE8D5, 0xB9C0B8),
    pair(0xC4CEC9, 0x8A9998),
    pair(0x262626, 0x5A5A5A),
    pair(0xB58900, 0x8C6D00),
    pair(0x6F8086, 0xA6B4B8),
    pair(0xA99A86, 0xD0C4B2),
];

const GRUVBOX: [LayerColors; 10] = [
    pair(0xFB4934, 0xFE8019),
    pair(0x458588, 0x83A598),
    pair(0xD3869B, 0xB16286),
    pair(0xB8BB26, 0x79740E),
    pair(0xEBDBB2, 0xD5C4A1),
    pair(0xBDAE93, 0x928374),
    pair(0x262626, 0x5A5A5A),
    pair(0xFABD2F, 0xD79921),
    pair(0x7D8791, 0xB0B8BF),
    pair(0x9C8F7E, 0xCFC2AD),
];

const CATPPUCCIN: [LayerColors; 10] = [
    pair(0xF38BA8, 0xFAB387),
    pair(0x89B4FA, 0x74C7EC),
    pair(0xCBA6F7, 0x7F5FB5),
    pair(0xA6E3A1, 0x5C9E63),
    pair(0xCDD6F4, 0xA6ADC8),
    pair(0xBCC0CC, 0x7F849C),
    pair(0x262626, 0x5A5A5A),
    pair(0xF9E2AF, 0xD3B56C),
    pair(0x9399B2, 0x6C7086),
    pair(0xB5A99A, 0xD8CEC2),
];

const ONEDARK: [LayerColors; 10] = [
    pair(0xE06C75, 0xD19A66),
    pair(0x61AFEF, 0x56B6C2),
    pair(0xC678DD, 0x8E5BB5),
    pair(0x98C379, 0x5F8F4A),
    pair(0xE6EAF0, 0xABB2BF),
    pair(0xB8BCC4, 0x7E8694),
    pair(0x262626, 0x5A5A5A),
    pair(0xE5C07B, 0xC39A4E),
    pair(0x6A7686, 0xA2AEBC),
    pair(0x9A9185, 0xCEC5B8),
];

const DRACULA: [LayerColors; 10] = [
    pair(0xFF5555, 0xFFB86C),
    pair(0x6272A4, 0x8BE9FD),
    pair(0xBD93F9, 0x7C5DB8),
    pair(0x50FA7B, 0x36B85E),
    pair(0xF8F8F2, 0xC5C8D6),
    pair(0xC8CCD8, 0x8A8FA3),
    pair(0x262626, 0x5A5A5A),
    pair(0xF1FA8C, 0xC9D46A),
    pair(0x7B82A6, 0xB0B6D0),
    pair(0xA79B8F, 0xD3C8BC),
];

const CLASSIC: [LayerColors; 10] = [
    pair(0xD63C32, 0xF0A64B),
    pair(0x3F6FD8, 0x7FB3F2),
    pair(0x8A9A4A, 0x5C6B2F),
    pair(0x3F8F5F, 0x2F6F4A),
    pair(0xF7F4EC, 0xD0C8B6),
    pair(0xD5D0C4, 0x999183),
    pair(0x262626, 0x5A5A5A),
    pair(0xF5D66A, 0xB89B38),
    pair(0x7D8BA0, 0xB6C2D4),
    pair(0xA09282, 0xD2C5B5),
];

const TERRACOTTA: [LayerColors; 10] = [
    pair(0xD96B43, 0xF0B08A),
    pair(0x4A6B8A, 0x8BAFC9),
    pair(0x9A7190, 0x6D4C66),
    pair(0x6F8A55, 0x9EB784),
    pair(0xF2EAD9, 0xCFC6B4),
    pair(0xD6CEC0, 0x9A9285),
    pair(0x262626, 0x5A5A5A),
    pair(0xE6C05A, 0xB59635),
    pair(0x7A8694, 0xB6C1CC),
    pair(0x9A8C7B, 0xCDBFAD),
];

const FOREST: [LayerColors; 10] = [
    pair(0x3E9E7E, 0x86D4B4),
    pair(0xC07A3A, 0xE8B578),
    pair(0x5B6FB5, 0x3F4F8A),
    pair(0x7A8F3A, 0xB3C56B),
    pair(0xF5F0E6, 0xCFC7B8),
    pair(0xD6CFC3, 0x978E7F),
    pair(0x262626, 0x5A5A5A),
    pair(0xF0D36A, 0xB79B3A),
    pair(0x7B8796, 0xB6C0CC),
    pair(0x9C8F82, 0xD0C3B6),
];

const NEON: [LayerColors; 10] = [
    pair(0xF28A3C, 0xFFC46B),
    pair(0x3A6FF0, 0x7FA8FF),
    pair(0xD85BD6, 0x8F3A9E),
    pair(0x19A88A, 0x63D6BE),
    pair(0xF8FAFC, 0xCFD5E0),
    pair(0xC9CFD8, 0x8993A1),
    pair(0x262626, 0x5A5A5A),
    pair(0xD7F25A, 0xA7C33A),
    pair(0x7B8494, 0xB3BCC9),
    pair(0x9B9188, 0xCCC2B7),
];

const KANAGAWAWAVE: [LayerColors; 10] = [
    pair(0xE46876, 0xFFA066),
    pair(0x658594, 0x7FB4CA),
    pair(0x957FB8, 0x6C5A86),
    pair(0x98BB6C, 0x76946A),
    pair(0xDCD7BA, 0xC8C093),
    pair(0xB8B4D0, 0x727169),
    pair(0x262626, 0x5A5A5A),
    pair(0xE6C384, 0xC0A36E),
    pair(0x9CABCA, 0x6C6A80),
    pair(0xBFAE8E, 0x8A7E65),
];

const KANAGAWADRAGON: [LayerColors; 10] = [
    pair(0xC4746E, 0xB98D7B),
    pair(0x658594, 0x8BA4B0),
    pair(0xA292A3, 0x6F6A80),
    pair(0x87A987, 0x5C735E),
    pair(0xC5C9C5, 0xA6A69C),
    pair(0xB4B8B0, 0x737C73),
    pair(0x262626, 0x5A5A5A),
    pair(0xC4B28A, 0x9C8B6B),
    pair(0x8992A7, 0x5F6678),
    pair(0xA6A69C, 0x7A8382),
];

const KANAGAWALOTUS: [LayerColors; 10] = [
    pair(0xC84053, 0xDE9800),
    pair(0x4D699B, 0x6693BF),
    pair(0x766B90, 0x544B78),
    pair(0x6F894E, 0x4E6537),
    pair(0xF2ECBC, 0xDCD5AC),
    pair(0xD9D3BC, 0x9A9582),
    pair(0x262626, 0x5A5A5A),
    pair(0xE98A00, 0xB06600),
    pair(0x8A8980, 0xB9B6A8),
    pair(0xA09CAC, 0x716B80),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_is_named_once_and_parses_back() {
        let mut ids = std::collections::BTreeSet::new();
        for theme in LayerTheme::ALL {
            assert!(ids.insert(theme.id()), "duplicate id {}", theme.id());
            assert_eq!(LayerTheme::from_id(theme.id()), Some(theme));
        }
        assert_eq!(LayerTheme::from_id("missing"), None);
        assert_eq!(LayerTheme::from_id("default"), Some(LayerTheme::Default));
    }

    #[test]
    fn the_default_preset_is_the_original_built_in_set() {
        for slot in ColourSlot::ALL {
            assert_eq!(LayerTheme::Default.colours(slot), slot.colours());
        }
    }

    #[test]
    fn every_preset_keeps_the_original_drill_colours() {
        let expected = LayerColors::default_for(LayerType::NcPrimary);
        for theme in LayerTheme::ALL {
            assert_eq!(
                theme.colours(ColourSlot::Drill),
                expected,
                "{} changed the drill colour",
                theme.id()
            );
        }
    }

    #[test]
    fn every_opaque_preset_is_opaque_in_every_slot() {
        for theme in LayerTheme::ALL {
            if theme == LayerTheme::Default {
                continue;
            }
            for slot in ColourSlot::ALL {
                let colours = theme.colours(slot);
                assert_eq!(colours.flash[3], 255, "{} {:?}", theme.id(), slot);
                assert_eq!(colours.draw[3], 255, "{} {:?}", theme.id(), slot);
            }
        }
    }

    #[test]
    fn presets_give_different_colours_to_slots() {
        for theme in LayerTheme::ALL {
            let top = theme.colours(ColourSlot::TopCopper);
            let bottom = theme.colours(ColourSlot::BottomCopper);
            assert_ne!(top.flash, bottom.flash, "{}", theme.id());
            assert_ne!(top.draw, bottom.draw, "{}", theme.id());
        }
    }
}
