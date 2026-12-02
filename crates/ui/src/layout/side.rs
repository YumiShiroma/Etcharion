//! One side stack: its width, its split and whether it is collapsed.

use serde::{Deserialize, Serialize};

use super::{SIDE_MAX, SIDE_MIN};

/// Geometry of one side stack.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Side {
    /// Width in points.
    #[serde(default)]
    pub width: f32,
    /// Whether the side is collapsed.
    #[serde(default)]
    pub collapsed: bool,
}

impl Default for Side {
    fn default() -> Self {
        Self {
            width: 300.0,
            collapsed: false,
        }
    }
}

impl Side {
    /// Width actually occupied, accounting for collapse.
    ///
    /// The width is clamped to the range the splitter allows: a layout written
    /// by an older build, or edited by hand, must not push the stack over the
    /// canvas and leave the checklist wider than the window.
    #[must_use]
    pub fn effective_width(self) -> f32 {
        if self.collapsed {
            0.0
        } else {
            self.width.clamp(SIDE_MIN, SIDE_MAX)
        }
    }
}
