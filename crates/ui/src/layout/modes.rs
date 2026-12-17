//! The saved enums: workspace mode, compositing, toolbar width, density, zoom
//! anchor and pointer profile.

use serde::{Deserialize, Serialize};

/// Which workspace the application is in.
#[derive(
    Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Layer review, editing, pours and film placement.
    ///
    /// A layout saved before the aperture and component modes were folded into
    /// the library windows names one of them; both open here, because the board
    /// is what those windows edit.
    #[serde(alias = "aperture", alias = "component")]
    #[default]
    Cam,
    /// Design-for-manufacturing checks, findings and repairs.
    ///
    /// A layout saved before the mode was renamed says `analysis`; the alias
    /// keeps it loading, and the next save writes `dfm`.
    #[serde(alias = "analysis")]
    Dfm,
    /// Arraying a board into a panel.
    Panelize,
    /// Paste openings derived from copper pads.
    Stencil,
}

/// Translation key naming the stack a collapsed side tab reopens.
pub(crate) fn hidden_panel_key(mode: Mode, left: bool) -> &'static str {
    match (left, mode) {
        (true, Mode::Cam) => "panel-tab-left-cam",
        (true, Mode::Panelize) => "panel-tab-left-panel",
        (true, Mode::Dfm) => "panel-tab-left-dfm",
        (true, Mode::Stencil) => "panel-tab-left-stencil",
        (false, Mode::Cam) => "panel-tab-right-cam",
        (false, Mode::Panelize) => "panel-tab-right-panel",
        (false, Mode::Dfm) => "panel-tab-right-dfm",
        (false, Mode::Stencil) => "panel-tab-right-stencil",
    }
}

impl Mode {
    /// Every mode, in the order the work happens: inspect in CAM, check in DFM,
    /// array into a panel, cut a stencil for it.
    pub const ALL: [Self; 4] = [Self::Cam, Self::Dfm, Self::Panelize, Self::Stencil];

    /// Short translation key for the top-bar chip.
    #[must_use]
    pub fn short_key(self) -> &'static str {
        match self {
            Self::Cam => "mode-cam-short",
            Self::Dfm => "mode-dfm-short",
            Self::Panelize => "mode-panelize-short",
            Self::Stencil => "mode-stencil-short",
        }
    }

    /// Translation key for the mode name.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Cam => "mode-cam",
            Self::Dfm => "mode-dfm",
            Self::Panelize => "mode-panelize",
            Self::Stencil => "mode-stencil",
        }
    }
}

/// Which way the layers composite.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Compositing {
    /// The top of the board paints last and covers what is under it.
    #[default]
    Over,
    /// The bottom paints last, so the stack reads from the other side.
    Under,
}

/// How wide the toolbar draws.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ToolbarWidth {
    /// Span the window, groups spread across it.
    #[default]
    Full,
    /// Huddled at the left edge.
    Left,
    /// Centred, with empty margins.
    Centered,
    /// Minimal height, icons only.
    Strip,
}

/// How much space the toolbar gives each tool.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    /// Icon and label.
    #[default]
    Labels,
    /// Icon only, with a tooltip.
    Icons,
    /// Smaller hit boxes.
    Compact,
}

/// What a zoom keeps under the cursor.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoomAnchor {
    /// The pointer.
    #[default]
    Cursor,
    /// The centre of the canvas.
    Centre,
    /// The space origin, so it stays put on screen.
    Origin,
}

/// Which pointer the user is holding.
///
/// The difference is real: a wheel notch is a discrete step, a two-finger
/// touchpad scroll is a continuous pan, and nothing in the event stream
/// separates them reliably, so the user says which device they use and it is
/// remembered.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputProfile {
    /// Wheel pans, Control+wheel zooms, drag pans.
    #[default]
    Mouse,
    /// Two-finger scroll pans, pinch zooms.
    Touchpad,
}
